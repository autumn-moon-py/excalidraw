/// 供标签避让与布局自检共用的二维几何判断。
library trpg_map_gen.geom;

import 'dart:math' as math;

import 'model.dart';

class Box {
  final double x0;
  final double y0;
  final double x1;
  final double y1;

  const Box(this.x0, this.y0, this.x1, this.y1);

  /// 两个盒子在留出 [pad] 间隙后是否仍有重叠（贴边不算）。
  bool hits(Box other, double pad) {
    return !(x1 + pad <= other.x0 ||
        other.x1 + pad <= x0 ||
        y1 + pad <= other.y0 ||
        other.y1 + pad <= y0);
  }

  /// 点是否在盒子内部，四周留 [inset] 内缩。
  bool contains(Pt p, double inset) {
    return p.x > x0 + inset &&
        p.x < x1 - inset &&
        p.y > y0 + inset &&
        p.y < y1 - inset;
  }
}

bool pointInPolygon(Pt p, List<Pt> poly) {
  if (poly.length < 3) {
    return false;
  }
  var inside = false;
  for (var i = 0, j = poly.length - 1; i < poly.length; j = i++) {
    final a = poly[i];
    final b = poly[j];
    if (((a.y > p.y) != (b.y > p.y)) &&
        (p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x)) {
      inside = !inside;
    }
  }
  return inside;
}

bool segmentsIntersect(Pt a, Pt b, Pt c, Pt d) {
  double orient(Pt p, Pt q, Pt r) =>
      (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x);
  final o1 = orient(a, b, c);
  final o2 = orient(a, b, d);
  final o3 = orient(c, d, a);
  final o4 = orient(c, d, b);
  if ((o1 > 0) != (o2 > 0) && (o3 > 0) != (o4 > 0)) {
    return true;
  }
  bool onSeg(Pt p, Pt q, Pt r) =>
      math.min(p.x, q.x) <= r.x &&
      r.x <= math.max(p.x, q.x) &&
      math.min(p.y, q.y) <= r.y &&
      r.y <= math.max(p.y, q.y);
  if (o1.abs() < 1e-9 && onSeg(a, b, c)) return true;
  if (o2.abs() < 1e-9 && onSeg(a, b, d)) return true;
  if (o3.abs() < 1e-9 && onSeg(c, d, a)) return true;
  if (o4.abs() < 1e-9 && onSeg(c, d, b)) return true;
  return false;
}

List<Pt> _boxCorners(Box b) => <Pt>[
      Pt(b.x0, b.y0),
      Pt(b.x1, b.y0),
      Pt(b.x1, b.y1),
      Pt(b.x0, b.y1),
    ];

List<List<Pt>> _boxEdges(Box b) {
  final c = _boxCorners(b);
  return <List<Pt>>[
    <Pt>[c[0], c[1]],
    <Pt>[c[1], c[2]],
    <Pt>[c[2], c[3]],
    <Pt>[c[3], c[0]],
  ];
}

/// 盒子与多边形是否相交；[pad] 为预留间隙。多边形内部凹口不阻挡。
bool boxIntersectsPolygon(Box box, List<Pt> poly, double pad) {
  if (poly.length < 3) {
    return false;
  }
  final b = Box(box.x0 - pad, box.y0 - pad, box.x1 + pad, box.y1 + pad);
  for (final p in poly) {
    if (p.x >= b.x0 && p.x <= b.x1 && p.y >= b.y0 && p.y <= b.y1) {
      return true;
    }
  }
  for (final c in _boxCorners(b)) {
    if (pointInPolygon(c, poly)) {
      return true;
    }
  }
  final edges = _boxEdges(b);
  for (var i = 0; i < poly.length; i++) {
    final a = poly[i];
    final e = poly[(i + 1) % poly.length];
    for (final edge in edges) {
      if (segmentsIntersect(a, e, edge[0], edge[1])) {
        return true;
      }
    }
  }
  return false;
}

bool polygonsIntersect(List<Pt> a, List<Pt> b) {
  if (a.length < 3 || b.length < 3) {
    return false;
  }
  for (final p in a) {
    if (pointInPolygon(p, b)) return true;
  }
  for (final p in b) {
    if (pointInPolygon(p, a)) return true;
  }
  for (var i = 0; i < a.length; i++) {
    final a1 = a[i];
    final a2 = a[(i + 1) % a.length];
    for (var j = 0; j < b.length; j++) {
      final b1 = b[j];
      final b2 = b[(j + 1) % b.length];
      if (segmentsIntersect(a1, a2, b1, b2)) return true;
    }
  }
  return false;
}
