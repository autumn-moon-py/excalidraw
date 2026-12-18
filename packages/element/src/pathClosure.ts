import { LINE_CONFIRM_THRESHOLD } from "@excalidraw/common";

import {
  lineSegment,
  pointDistance,
  pointFrom,
  pointsEqual,
  segmentsIntersectAt,
} from "@excalidraw/math";

import type { LocalPoint } from "@excalidraw/math";

const MIN_CLOSED_LOOP_AREA = 0.01;

export type PathClosureMode = "endpoint" | "segment";

export type PathClosureResult = {
  closed: boolean;
  mode: PathClosureMode | null;
  /** 闭合后的点位，闭合时首尾点严格相等 */
  points: readonly LocalPoint[];
  /** 闭合后保留的原始点索引范围（用于同步压感等附属数据） */
  sourceStartIndex: number;
  sourceEndIndex: number;
};

const createOpenResult = (
  points: readonly LocalPoint[],
): PathClosureResult => ({
  closed: false,
  mode: null,
  points,
  sourceStartIndex: 0,
  sourceEndIndex: Math.max(points.length - 1, 0),
});

const getLoopArea = (points: readonly LocalPoint[]) => {
  let doubleArea = 0;
  for (let i = 0; i < points.length - 1; i++) {
    doubleArea +=
      points[i][0] * points[i + 1][1] - points[i + 1][0] * points[i][1];
  }
  return Math.abs(doubleArea) / 2;
};

const isValidClosedLoop = (points: readonly LocalPoint[]) => {
  return (
    points.length >= 4 &&
    pointsEqual(points[0], points[points.length - 1]) &&
    getLoopArea(points) > MIN_CLOSED_LOOP_AREA
  );
};

const getClosestPointOnSegment = (
  point: LocalPoint,
  segmentStart: LocalPoint,
  segmentEnd: LocalPoint,
): LocalPoint => {
  const dx = segmentEnd[0] - segmentStart[0];
  const dy = segmentEnd[1] - segmentStart[1];
  const lengthSquared = dx * dx + dy * dy;

  if (lengthSquared === 0) {
    return pointFrom<LocalPoint>(segmentStart[0], segmentStart[1]);
  }

  const t = Math.max(
    0,
    Math.min(
      1,
      ((point[0] - segmentStart[0]) * dx + (point[1] - segmentStart[1]) * dy) /
        lengthSquared,
    ),
  );

  return pointFrom<LocalPoint>(
    segmentStart[0] + dx * t,
    segmentStart[1] + dy * t,
  );
};

const buildSegmentClosure = (
  points: readonly LocalPoint[],
  segmentIndex: number,
  snapPoint: LocalPoint,
): PathClosureResult | null => {
  const closingPoint = pointFrom<LocalPoint>(snapPoint[0], snapPoint[1]);
  const loopPoints: LocalPoint[] = [
    closingPoint,
    ...points.slice(segmentIndex + 1, points.length - 1),
    pointFrom<LocalPoint>(closingPoint[0], closingPoint[1]),
  ];

  if (!isValidClosedLoop(loopPoints)) {
    return null;
  }

  return {
    closed: true,
    mode: "segment",
    points: loopPoints,
    sourceStartIndex: segmentIndex + 1,
    sourceEndIndex: points.length - 2,
  };
};

/**
 * 检测一条折线/自由绘制路径是否在视觉上闭合。
 *
 * 1. 首尾点距离在阈值（按屏幕像素换算）内，吸附末点到首点。
 * 2. 末点落在前面的某条线段上，吸附到垂足并裁剪掉线段之后的多余部分。
 * 3. 末段与前面的某条线段相交，裁剪到交点后闭合。
 */
export const detectPathClosure = (
  points: readonly LocalPoint[],
  zoomValue = 1,
): PathClosureResult => {
  const openResult = createOpenResult(points);

  if (points.length < 4) {
    return openResult;
  }

  // 自由绘制在抬起指针时会追加一个末点，可能与前一个点重合，检测前先忽略末尾重复点
  let endIndex = points.length - 1;
  while (endIndex > 0 && pointsEqual(points[endIndex], points[endIndex - 1])) {
    endIndex--;
  }

  if (endIndex < 3) {
    return openResult;
  }

  const effectivePoints = points.slice(0, endIndex + 1);
  const threshold = LINE_CONFIRM_THRESHOLD / (zoomValue || 1);
  const firstPoint = effectivePoints[0];
  const lastPoint = effectivePoints[effectivePoints.length - 1];

  // 1. 首尾靠近
  if (pointDistance(firstPoint, lastPoint) <= threshold) {
    const loopPoints: LocalPoint[] = [
      ...effectivePoints.slice(0, -1),
      pointFrom<LocalPoint>(firstPoint[0], firstPoint[1]),
    ];

    if (isValidClosedLoop(loopPoints)) {
      return {
        closed: true,
        mode: "endpoint",
        points: loopPoints,
        sourceStartIndex: 0,
        sourceEndIndex: endIndex,
      };
    }
  }

  // 至少保留三个顶点，因此不检测紧邻末段的最后一条较早线段
  const maxEarlierSegmentIndex = effectivePoints.length - 4;
  if (maxEarlierSegmentIndex < 0) {
    return openResult;
  }

  // 2. 末点落在前面的线段上
  let bestEndpointSnap: {
    point: LocalPoint;
    segmentIndex: number;
    distance: number;
  } | null = null;

  for (let i = 0; i <= maxEarlierSegmentIndex; i++) {
    const closestPoint = getClosestPointOnSegment(
      lastPoint,
      effectivePoints[i],
      effectivePoints[i + 1],
    );
    const distance = pointDistance(lastPoint, closestPoint);

    if (
      distance <= threshold &&
      (!bestEndpointSnap || distance < bestEndpointSnap.distance)
    ) {
      bestEndpointSnap = {
        point: closestPoint,
        segmentIndex: i,
        distance,
      };
    }
  }

  if (bestEndpointSnap) {
    const result = buildSegmentClosure(
      effectivePoints,
      bestEndpointSnap.segmentIndex,
      bestEndpointSnap.point,
    );
    if (result) {
      return result;
    }
  }

  // 3. 末段穿过前面的线段
  const lastSegmentStart = effectivePoints[effectivePoints.length - 2];
  const lastSegment = lineSegment<LocalPoint>(lastSegmentStart, lastPoint);

  let bestIntersection: {
    point: LocalPoint;
    segmentIndex: number;
    distanceFromLastSegmentStart: number;
  } | null = null;

  for (let i = 0; i <= maxEarlierSegmentIndex; i++) {
    const intersection = segmentsIntersectAt<LocalPoint>(
      lineSegment<LocalPoint>(effectivePoints[i], effectivePoints[i + 1]),
      lastSegment,
    );

    if (!intersection) {
      continue;
    }

    const distanceFromLastSegmentStart = pointDistance(
      lastSegmentStart,
      intersection,
    );

    if (
      !bestIntersection ||
      distanceFromLastSegmentStart <
        bestIntersection.distanceFromLastSegmentStart
    ) {
      bestIntersection = {
        point: intersection,
        segmentIndex: i,
        distanceFromLastSegmentStart,
      };
    }
  }

  if (bestIntersection) {
    const result = buildSegmentClosure(
      effectivePoints,
      bestIntersection.segmentIndex,
      bestIntersection.point,
    );
    if (result) {
      return result;
    }
  }

  return openResult;
};
