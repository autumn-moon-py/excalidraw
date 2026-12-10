import 'dart:math' as math;

import 'model.dart';

const String wallColor = '#1e1e1e';
const String doorColor = '#495057';
const String pathColor = '#868e96';
const String textColor = '#343a40';
const String structureGroup = '结构';
const String roadGroup = '道路';

/// 生成结果，`nodes` 直接对应 wb 场景描述里的 nodes。
class SceneDoc {
  final List<Map<String, dynamic>> nodes = <Map<String, dynamic>>[];
}

SceneDoc buildScene(MapPlan plan) {
  final doc = SceneDoc();
  final maxWidth = plan.floors.fold<double>(
    0,
    (value, floor) => floor.width > value ? floor.width : value,
  );
  final stride = maxWidth * plan.cell + plan.gap * plan.cell;
  for (var i = 0; i < plan.floors.length; i++) {
    _buildFloor(doc, plan, plan.floors[i], i * stride);
  }
  return doc;
}

void _buildFloor(SceneDoc doc, MapPlan plan, Floor floor, double ox) {
  final double cell = plan.cell;
  final walls = <_Seg>[];
  final openings = <_Opening>[];

  for (final region in floor.regions) {
    if (region.polygon != null) {
      _addPolygon(doc, plan, floor, region, ox);
      continue;
    }
    final x0 = ox + region.x * cell;
    final y0 = region.y * cell;
    final x1 = x0 + region.w * cell;
    final y1 = y0 + region.h * cell;
    walls
      ..add(_Seg(true, y0, x0, x1))
      ..add(_Seg(true, y1, x0, x1))
      ..add(_Seg(false, x0, y0, y1))
      ..add(_Seg(false, x1, y0, y1));
    for (final door in region.doors) {
      final opening = _opening(plan, region, door, ox);
      if (opening != null) {
        openings.add(opening);
      }
    }
  }

  for (final seg in _subtract(_merge(walls), openings)) {
    final a = seg.horizontal ? Pt(seg.a, seg.coord) : Pt(seg.coord, seg.a);
    final b = seg.horizontal ? Pt(seg.b, seg.coord) : Pt(seg.coord, seg.b);
    _line(
        doc,
        <Pt>[a, b],
        wallColor,
        plan.wallWidth,
        <String>[
          _floorGroup(floor, structureGroup),
          floor.name,
        ]);
  }

  for (final region in floor.regions) {
    if (region.polygon != null) {
      continue;
    }
    for (final door in region.doors) {
      _addDoor(doc, plan, floor, region, door, ox);
    }
    _addRegionLabel(doc, plan, floor, region, ox);
  }

  for (final wall in floor.walls) {
    _line(
      doc,
      <Pt>[
        Pt(ox + wall.a.x * cell, wall.a.y * cell),
        Pt(ox + wall.b.x * cell, wall.b.y * cell),
      ],
      wallColor,
      plan.wallWidth,
      <String>[
        _floorGroup(floor, wall.group ?? structureGroup),
        floor.name,
      ],
    );
  }

  for (final path in floor.paths) {
    final points =
        path.points.map<Pt>((p) => Pt(ox + p.x * cell, p.y * cell)).toList();
    final half = path.width * cell / 2;
    for (final sign in <double>[-1, 1]) {
      final offset = _offsetPolyline(points, half * sign);
      if (offset.length >= 2) {
        _line(doc, offset, pathColor, 4, <String>[
          _floorGroup(floor, path.group ?? roadGroup),
          floor.name,
        ]);
      }
    }
  }
}

void _addPolygon(
  SceneDoc doc,
  MapPlan plan,
  Floor floor,
  Region region,
  double ox,
) {
  final cell = plan.cell;
  final points =
      region.polygon!.map<Pt>((p) => Pt(ox + p.x * cell, p.y * cell)).toList();
  if (points.length < 3) {
    return;
  }
  _line(
      doc,
      <Pt>[...points, points.first],
      wallColor,
      plan.wallWidth,
      <String>[
        _floorGroup(floor, region.groupName),
        floor.name,
      ]);
  var cx = 0.0;
  var cy = 0.0;
  for (final p in points) {
    cx += p.x;
    cy += p.y;
  }
  _text(
    doc,
    region.id,
    cx / points.length,
    cy / points.length,
    120,
    <String>[_floorGroup(floor, region.groupName), floor.name],
  );
  if (region.name != null && region.name!.isNotEmpty) {
    _text(
      doc,
      region.name!,
      cx / points.length,
      cy / points.length + 150,
      90,
      <String>[_floorGroup(floor, region.groupName), floor.name],
    );
  }
}

void _addRegionLabel(
  SceneDoc doc,
  MapPlan plan,
  Floor floor,
  Region region,
  double ox,
) {
  final cell = plan.cell;
  final x = ox + region.x * cell + 24;
  final y = region.y * cell + 18;
  final group = <String>[_floorGroup(floor, region.groupName), floor.name];
  _text(doc, region.id, x, y, 120, group);
  if (region.name != null && region.name!.isNotEmpty) {
    _text(doc, region.name!, x, y + 150, 90, group);
  }
}

_Opening? _opening(MapPlan plan, Region region, Door door, double ox) {
  final cell = plan.cell;
  final x0 = ox + region.x * cell;
  final y0 = region.y * cell;
  final x1 = x0 + region.w * cell;
  final y1 = y0 + region.h * cell;
  final half = door.width * cell / 2;

  final bool horizontal =
      door.side == WallSide.north || door.side == WallSide.south;
  final double start = horizontal ? x0 : y0;
  final double end = horizontal ? x1 : y1;
  final double coord;
  switch (door.side) {
    case WallSide.north:
      coord = y0;
      break;
    case WallSide.south:
      coord = y1;
      break;
    case WallSide.west:
      coord = x0;
      break;
    case WallSide.east:
      coord = x1;
      break;
  }

  final center = start + (end - start) * door.at;
  final a = math.max(start, center - half);
  final b = math.min(end, center + half);
  if (b - a <= 1) {
    return null;
  }
  return _Opening(horizontal, coord, a, b);
}

void _addDoor(
  SceneDoc doc,
  MapPlan plan,
  Floor floor,
  Region region,
  Door door,
  double ox,
) {
  final cell = plan.cell;
  final x0 = ox + region.x * cell;
  final y0 = region.y * cell;
  final x1 = x0 + region.w * cell;
  final y1 = y0 + region.h * cell;

  final Pt p0;
  final Pt p1;
  final Pt inward;
  switch (door.side) {
    case WallSide.north:
      p0 = Pt(x0, y0);
      p1 = Pt(x1, y0);
      inward = const Pt(0, 1);
      break;
    case WallSide.south:
      p0 = Pt(x0, y1);
      p1 = Pt(x1, y1);
      inward = const Pt(0, -1);
      break;
    case WallSide.west:
      p0 = Pt(x0, y0);
      p1 = Pt(x0, y1);
      inward = const Pt(1, 0);
      break;
    case WallSide.east:
      p0 = Pt(x1, y0);
      p1 = Pt(x1, y1);
      inward = const Pt(-1, 0);
      break;
  }

  final group = <String>[_floorGroup(floor, region.groupName), floor.name];
  final dir = _unit(p0, p1);
  final length = _dist(p0, p1);
  final half = door.width * cell / 2;
  final ta = (door.at * length - half).clamp(0.0, length);
  final tb = (door.at * length + half).clamp(0.0, length);
  final a = _along(p0, dir, ta);
  final b = _along(p0, dir, tb);
  final swing = door.inward ? inward : Pt(-inward.x, -inward.y);

  if (door.doubleLeaf) {
    final hingeA = door.hinge == DoorHinge.near ? a : b;
    final hingeB = door.hinge == DoorHinge.near ? b : a;
    final closedA = door.hinge == DoorHinge.near ? dir : Pt(-dir.x, -dir.y);
    final closedB = Pt(-closedA.x, -closedA.y);
    _arcLeaf(doc, hingeA, closedA, swing, (tb - ta) / 2, plan, group);
    _arcLeaf(doc, hingeB, closedB, swing, (tb - ta) / 2, plan, group);
  } else {
    final hinge = door.hinge == DoorHinge.near ? a : b;
    final closed = door.hinge == DoorHinge.near ? dir : Pt(-dir.x, -dir.y);
    _arcLeaf(doc, hinge, closed, swing, tb - ta, plan, group);
  }
}

/// 从关闭位置扫 90 度到开启位置，再补一条门扇线。
void _arcLeaf(
  SceneDoc doc,
  Pt hinge,
  Pt closed,
  Pt swing,
  double radius,
  MapPlan plan,
  List<String> group,
) {
  if (radius <= 0) {
    return;
  }
  var open = Pt(-closed.y, closed.x);
  if (_dot(open, swing) < 0) {
    open = Pt(-open.x, -open.y);
  }
  final a0 = math.atan2(closed.y, closed.x);
  final a1 = math.atan2(open.y, open.x);
  var delta = a1 - a0;
  while (delta > math.pi) {
    delta -= 2 * math.pi;
  }
  while (delta < -math.pi) {
    delta += 2 * math.pi;
  }
  final points = <Pt>[];
  const steps = 16;
  for (var i = 0; i <= steps; i++) {
    final angle = a0 + delta * i / steps;
    points.add(Pt(
      hinge.x + math.cos(angle) * radius,
      hinge.y + math.sin(angle) * radius,
    ));
  }
  _line(doc, points, doorColor, plan.doorWidth, group);
  _line(doc, <Pt>[hinge, points.last], doorColor, plan.doorWidth, group);
}

List<Pt> _offsetPolyline(List<Pt> points, double offset) {
  if (points.length < 2) {
    return const <Pt>[];
  }
  final out = <Pt>[];
  for (var i = 0; i < points.length; i++) {
    final Pt normal;
    if (i == 0) {
      normal = _normal(points[0], points[1]);
    } else if (i == points.length - 1) {
      normal = _normal(points[i - 1], points[i]);
    } else {
      final n1 = _normal(points[i - 1], points[i]);
      final n2 = _normal(points[i], points[i + 1]);
      final nx = n1.x + n2.x;
      final ny = n1.y + n2.y;
      final len = math.sqrt(nx * nx + ny * ny);
      normal = len < 1e-6 ? n1 : Pt(nx / len, ny / len);
    }
    out.add(Pt(
      points[i].x + normal.x * offset,
      points[i].y + normal.y * offset,
    ));
  }
  return out;
}

Pt _normal(Pt a, Pt b) {
  final dx = b.x - a.x;
  final dy = b.y - a.y;
  final len = math.sqrt(dx * dx + dy * dy);
  if (len < 1e-6) {
    return const Pt(0, 0);
  }
  return Pt(-dy / len, dx / len);
}

void _line(
  SceneDoc doc,
  List<Pt> points,
  String color,
  double width,
  List<String> group,
) {
  if (points.length < 2) {
    return;
  }
  doc.nodes.add(<String, dynamic>{
    'type': 'line',
    'points': points.map<List<double>>((p) => <double>[p.x, p.y]).toList(),
    'stroke': color,
    'sw': width,
    'group': group,
  });
}

void _text(
  SceneDoc doc,
  String text,
  double x,
  double y,
  double fs,
  List<String> group,
) {
  doc.nodes.add(<String, dynamic>{
    'type': 'text',
    'text': text,
    'x': x,
    'y': y,
    'fs': fs,
    'stroke': textColor,
    'group': group,
  });
}

class _Seg {
  final bool horizontal;
  final double coord;
  final double a;
  final double b;

  _Seg(this.horizontal, this.coord, this.a, this.b);
}

class _Opening {
  final bool horizontal;
  final double coord;
  final double a;
  final double b;

  _Opening(this.horizontal, this.coord, this.a, this.b);
}

List<_Seg> _merge(List<_Seg> segments) {
  final buckets = <String, List<_Seg>>{};
  for (final seg in segments) {
    final key = '${seg.horizontal ? 'h' : 'v'}_${seg.coord.toStringAsFixed(2)}';
    buckets.putIfAbsent(key, () => <_Seg>[]).add(seg);
  }
  final out = <_Seg>[];
  buckets.forEach((_, list) {
    list.sort((a, b) => a.a.compareTo(b.a));
    var start = list.first.a;
    var end = list.first.b;
    for (var i = 1; i < list.length; i++) {
      final seg = list[i];
      if (seg.a <= end + 0.01) {
        if (seg.b > end) {
          end = seg.b;
        }
      } else {
        out.add(_Seg(list.first.horizontal, list.first.coord, start, end));
        start = seg.a;
        end = seg.b;
      }
    }
    out.add(_Seg(list.first.horizontal, list.first.coord, start, end));
  });
  return out;
}

List<_Seg> _subtract(List<_Seg> walls, List<_Opening> openings) {
  final out = <_Seg>[];
  for (final wall in walls) {
    var pieces = <List<double>>[
      <double>[wall.a, wall.b],
    ];
    for (final opening in openings) {
      if (opening.horizontal != wall.horizontal ||
          (opening.coord - wall.coord).abs() > 0.01) {
        continue;
      }
      final next = <List<double>>[];
      for (final piece in pieces) {
        if (opening.b <= piece[0] || opening.a >= piece[1]) {
          next.add(piece);
          continue;
        }
        if (opening.a > piece[0]) {
          next.add(<double>[piece[0], opening.a]);
        }
        if (opening.b < piece[1]) {
          next.add(<double>[opening.b, piece[1]]);
        }
      }
      pieces = next;
    }
    for (final piece in pieces) {
      if (piece[1] - piece[0] > 0.5) {
        out.add(_Seg(wall.horizontal, wall.coord, piece[0], piece[1]));
      }
    }
  }
  return out;
}

Pt _unit(Pt a, Pt b) {
  final dx = b.x - a.x;
  final dy = b.y - a.y;
  final len = math.sqrt(dx * dx + dy * dy);
  if (len < 1e-6) {
    return const Pt(1, 0);
  }
  return Pt(dx / len, dy / len);
}

Pt _along(Pt origin, Pt dir, double distance) {
  return Pt(origin.x + dir.x * distance, origin.y + dir.y * distance);
}

double _dist(Pt a, Pt b) {
  final dx = b.x - a.x;
  final dy = b.y - a.y;
  return math.sqrt(dx * dx + dy * dy);
}

double _dot(Pt a, Pt b) => a.x * b.x + a.y * b.y;

/// 组名带楼层前缀，避免同名区域跨层联动。
String _floorGroup(Floor floor, String name) => '${floor.name}-$name';
