import 'dart:math' as math;

import 'geom.dart';
import 'model.dart';

const String wallColor = '#1e1e1e';
const String doorColor = '#495057';
const String pathColor = '#868e96';
const String fixtureColor = '#868e96';
const String fixtureFill = '#f1f3f5';
const String textColor = '#343a40';
const String structureGroup = '结构';
const String roadGroup = '道路';
const String fixtureGroup = '陈设';
const String stairGroup = '楼梯';

/// 一个图层：key 用于生成稳定的分组 id，name 是图层面板里的显示名。
class _Layer {
  final String key;
  final String name;

  const _Layer(this.key, this.name);
}

/// 单层楼的图层表：负责区域重名编号、组键到图层的解析。
class _FloorLayers {
  final Floor floor;
  final _Layer structure = const _Layer(structureGroup, structureGroup);
  final _Layer road = const _Layer(roadGroup, roadGroup);
  final _Layer fixture = const _Layer(fixtureGroup, fixtureGroup);
  final _Layer stair = const _Layer(stairGroup, stairGroup);
  final Map<String, _Layer> _byKey = <String, _Layer>{};
  final Map<String, _Layer> _byId = <String, _Layer>{};

  _FloorLayers(this.floor) {
    final order = <String>[];
    final bases = <String, String>{};
    for (final region in floor.regions) {
      final key = region.groupName;
      if (!bases.containsKey(key)) {
        order.add(key);
        bases[key] = region.layer ?? region.name ?? region.id;
      }
    }
    final totals = <String, int>{};
    for (final base in bases.values) {
      totals[base] = (totals[base] ?? 0) + 1;
    }
    final seen = <String, int>{};
    final layers = <String, _Layer>{};
    for (final key in order) {
      final base = bases[key]!;
      var display = base;
      if (totals[base]! > 1) {
        final index = (seen[base] ?? 0) + 1;
        seen[base] = index;
        display = '$base$index';
      }
      final layer = _Layer(key, display);
      layers[key] = layer;
      _byKey[key] = layer;
    }
    for (final region in floor.regions) {
      _byId[region.id] = layers[region.groupName]!;
    }
  }

  _Layer region(Region region) => _byKey[region.groupName]!;

  /// 组键可写区域 id/组名，也可写独立图层名（如 楼梯、隐藏房）。
  _Layer resolve(String? key, _Layer fallback) {
    if (key == null || key.isEmpty) {
      return fallback;
    }
    return _byKey[key] ?? _byId[key] ?? _Layer(key, key);
  }
}

/// 分组引用：显式给出 id 以按楼层隔离，name 仅作为图层面板显示名。
List<Map<String, String>> _groups(_FloorLayers layers, _Layer layer) {
  return <Map<String, String>>[
    <String, String>{'id': '${layers.floor.name}-${layer.key}', 'name': layer.name},
    <String, String>{'id': layers.floor.name, 'name': layers.floor.layerName},
  ];
}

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
  final layers = _FloorLayers(floor);
  final walls = <_Seg>[];
  final openings = <_Opening>[];
  final edges = <_Edge>[];
  final startIndex = doc.nodes.length;

  for (final region in floor.regions) {
    if (region.polygon != null) {
      _addPolygon(doc, plan, floor, region, ox, layers);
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
    edges
      ..add(_Edge(true, y0, x0, x1, region.groupName))
      ..add(_Edge(true, y1, x0, x1, region.groupName))
      ..add(_Edge(false, x0, y0, y1, region.groupName))
      ..add(_Edge(false, x1, y0, y1, region.groupName));
    for (final door in region.doors) {
      final opening = _opening(plan, region, door, ox);
      if (opening != null) {
        openings.add(opening);
      }
    }
  }

  openings.addAll(_sharedEdgesSameGroup(edges));

  if (plan.wallGrouping == WallGrouping.region) {
    _addRegionWalls(doc, plan, floor, ox, layers, edges, openings);
    _addDoorMasks(doc, plan, floor, ox, layers);
  } else {
    for (final seg in _subtract(_merge(walls), openings)) {
      final a = seg.horizontal ? Pt(seg.a, seg.coord) : Pt(seg.coord, seg.a);
      final b = seg.horizontal ? Pt(seg.b, seg.coord) : Pt(seg.coord, seg.b);
      _line(
          doc,
          <Pt>[a, b],
          wallColor,
          plan.wallWidth,
          _groups(layers, layers.structure));
    }
  }

  for (final region in floor.regions) {
    if (region.polygon != null) {
      continue;
    }
    for (final door in region.doors) {
      _addDoor(doc, plan, floor, region, door, ox, layers);
    }
    _addRegionLabel(doc, plan, floor, region, ox, layers);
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
      _groups(layers, layers.resolve(wall.group, layers.structure)),
    );
  }

  for (final path in floor.paths) {
    final points =
        path.points.map<Pt>((p) => Pt(ox + p.x * cell, p.y * cell)).toList();
    final half = path.width * cell / 2;
    final group = _groups(layers, layers.resolve(path.group, layers.road));
    for (final sign in <double>[-1, 1]) {
      final offset = _offsetPolyline(points, half * sign);
      if (offset.length >= 2) {
        _line(doc, offset, pathColor, 4, group);
      }
    }
  }

  for (final fixture in floor.fixtures) {
    final group = _groups(layers, layers.resolve(fixture.group, layers.fixture));
    if (fixture.polygon != null) {
      final pts =
          fixture.polygon!.map<Pt>((p) => Pt(ox + p.x * cell, p.y * cell)).toList();
      if (pts.length >= 3) {
        doc.nodes.add(<String, dynamic>{
          'type': 'line',
          'points': <List<double>>[
            ...pts.map<List<double>>((p) => <double>[p.x, p.y]),
            <double>[pts.first.x, pts.first.y],
          ],
          'stroke': fixtureColor,
          'fill': fixtureFill,
          'sw': 4,
          'rough': 0,
          'group': group,
        });
      }
      continue;
    }
    doc.nodes.add(<String, dynamic>{
      'type': fixture.ellipse ? 'ellipse' : 'rect',
      'x': ox + fixture.x * cell,
      'y': fixture.y * cell,
      'w': fixture.w * cell,
      'h': fixture.h * cell,
      'stroke': fixtureColor,
      'fill': fixtureFill,
      'sw': 4,
      'rough': 0,
      'round': fixture.round,
      'group': group,
    });
  }

  for (final stairs in floor.stairs) {
    final group = _groups(layers, layers.resolve(stairs.group, layers.stair));
    final x0 = ox + stairs.x * cell;
    final y0 = stairs.y * cell;
    final x1 = x0 + stairs.w * cell;
    final y1 = y0 + stairs.h * cell;
    _line(doc, <Pt>[Pt(x0, y0), Pt(x0, y1)], wallColor, 6, group);
    _line(doc, <Pt>[Pt(x1, y0), Pt(x1, y1)], wallColor, 6, group);
    if (stairs.vertical) {
      for (var i = 1; i < stairs.steps; i++) {
        final y = y0 + (y1 - y0) * i / stairs.steps;
        _line(doc, <Pt>[Pt(x0, y), Pt(x1, y)], pathColor, 4, group);
      }
    } else {
      for (var i = 1; i < stairs.steps; i++) {
        final x = x0 + (x1 - x0) * i / stairs.steps;
        _line(doc, <Pt>[Pt(x, y0), Pt(x, y1)], pathColor, 4, group);
      }
    }
  }

  for (final mask in floor.masks) {
    final group = _groups(layers, layers.resolve(mask.group, layers.structure));
    doc.nodes.add(<String, dynamic>{
      'type': 'rect',
      'x': ox + mask.x * cell,
      'y': mask.y * cell,
      'w': mask.w * cell,
      'h': mask.h * cell,
      'stroke': mask.color,
      'fill': mask.color,
      'sw': 1,
      'rough': 0,
      'group': group,
    });
  }

  for (var i = startIndex; i < doc.nodes.length; i++) {
    doc.nodes[i]['floor'] = floor.name;
  }
}

/// region 模式：所有房间墙体保持全封闭，只扣除同组相邻区域的内部共边；
/// 门洞与通道口由所属房间的白色覆盖线在显示时盖出缺口，隐藏房间时白线与门
/// 一并消失，邻近房间墙体自然恢复封闭。共墙在各组生成的重合线几何与种子一致。
void _addRegionWalls(
  SceneDoc doc,
  MapPlan plan,
  Floor floor,
  double ox,
  _FloorLayers layers,
  List<_Edge> edges,
  List<_Opening> openings,
) {
  final pieces = <_Edge>[];
  for (final edge in edges) {
    final applicable = openings
        .where((opening) => opening.group != null && opening.group == edge.group)
        .toList();
    for (final seg in _subtract(
      <_Seg>[_Seg(edge.horizontal, edge.coord, edge.a, edge.b)],
      applicable,
    )) {
      if (seg.b - seg.a > 0.5) {
        pieces.add(_Edge(seg.horizontal, seg.coord, seg.a, seg.b, edge.group));
      }
    }
  }

  final order = <String>[];
  for (final region in floor.regions) {
    if (!order.contains(region.groupName)) {
      order.add(region.groupName);
    }
  }

  final buckets = <String, List<_Edge>>{};
  for (final piece in pieces) {
    final key =
        '${piece.horizontal ? 'h' : 'v'}_${piece.coord.toStringAsFixed(2)}';
    buckets.putIfAbsent(key, () => <_Edge>[]).add(piece);
  }
  final keys = buckets.keys.toList()..sort();
  for (final key in keys) {
    final list = buckets[key]!;
    final points = <double>[];
    for (final piece in list) {
      points
        ..add(piece.a)
        ..add(piece.b);
    }
    points.sort();
    final breaks = <double>[];
    for (final point in points) {
      if (breaks.isEmpty || (point - breaks.last).abs() > 0.01) {
        breaks.add(point);
      }
    }
    final horizontal = list.first.horizontal;
    final coord = list.first.coord;
    for (var i = 0; i + 1 < breaks.length; i++) {
      final a = breaks[i];
      final b = breaks[i + 1];
      if (b - a <= 0.5) {
        continue;
      }
      final mid = (a + b) / 2;
      final cover = <String>[];
      for (final piece in list) {
        if (piece.a <= mid + 0.01 &&
            piece.b >= mid - 0.01 &&
            !cover.contains(piece.group)) {
          cover.add(piece.group);
        }
      }
      if (cover.isEmpty) {
        continue;
      }
      cover.sort((a, b) => order.indexOf(a).compareTo(order.indexOf(b)));
      final seed = _seedFor('${floor.name}|$key|'
          '${a.toStringAsFixed(2)}|${b.toStringAsFixed(2)}');
      final pa = horizontal ? Pt(a, coord) : Pt(coord, a);
      final pb = horizontal ? Pt(b, coord) : Pt(coord, b);
      for (final groupKey in cover) {
        final layer = layers.resolve(groupKey, layers.structure);
        _line(doc, <Pt>[pa, pb], wallColor, plan.wallWidth,
            _groups(layers, layer), seed: seed);
      }
    }
  }
}

/// 在封闭墙体上，用白色覆盖线盖出门洞/通道口；归门所属房间组，
/// 放在墙线之后、门扇与开启弧之前，不会遮挡门线，随房间隐藏一起消失。
void _addDoorMasks(
  SceneDoc doc,
  MapPlan plan,
  Floor floor,
  double ox,
  _FloorLayers layers,
) {
  for (final region in floor.regions) {
    if (region.polygon != null) {
      continue;
    }
    final group = _groups(layers, layers.region(region));
    for (final door in region.doors) {
      final opening = _opening(plan, region, door, ox);
      if (opening == null) {
        continue;
      }
      final a = opening.horizontal
          ? Pt(opening.a, opening.coord)
          : Pt(opening.coord, opening.a);
      final b = opening.horizontal
          ? Pt(opening.b, opening.coord)
          : Pt(opening.coord, opening.b);
      doc.nodes.add(<String, dynamic>{
        'type': 'line',
        'points': <List<double>>[
          <double>[a.x, a.y],
          <double>[b.x, b.y],
        ],
        'stroke': '#ffffff',
        'sw': plan.wallWidth + 8,
        'rough': 0,
        'group': group,
      });
    }
  }
}

/// 由几何生成稳定的 31 位种子，让跨房间重复墙线的手绘抖动完全重合。
int _seedFor(String key) {
  var hash = 2166136261;
  for (final code in key.codeUnits) {
    hash ^= code;
    hash = (hash * 16777619) & 0x7fffffff;
  }
  final seed = hash & 0x7fffffff;
  return seed == 0 ? 1 : seed;
}

void _addPolygon(
  SceneDoc doc,
  MapPlan plan,
  Floor floor,
  Region region,
  double ox,
  _FloorLayers layers,
) {
  final cell = plan.cell;
  final points =
      region.polygon!.map<Pt>((p) => Pt(ox + p.x * cell, p.y * cell)).toList();
  if (points.length < 3) {
    return;
  }
  final wallLayer = plan.wallGrouping == WallGrouping.region
      ? layers.region(region)
      : layers.structure;
  _line(
      doc,
      <Pt>[...points, points.first],
      wallColor,
      plan.wallWidth,
      _groups(layers, wallLayer));
  var cx = 0.0;
  var cy = 0.0;
  for (final p in points) {
    cx += p.x;
    cy += p.y;
  }
  if (!region.showLabel) {
    return;
  }
  final group = _groups(layers, layers.region(region));
  final centerX = cx / points.length;
  final centerY = cy / points.length;
  final hasName = region.name != null && region.name!.isNotEmpty;
  final idW = region.showId ? _textWidthPx(region.id, 120) : 0.0;
  final nameW = hasName ? _textWidthPx(region.name!, 90) : 0.0;
  final idH = region.showId ? 120 * 1.15 : 0.0;
  final nameH = hasName ? 90 * 1.15 : 0.0;
  final gap = region.showId && hasName ? 10.0 : 0.0;
  var top = centerY - (idH + gap + nameH) / 2;
  if (region.showId) {
    _text(doc, region.id, centerX - idW / 2, top, 120, group);
    top += idH + gap;
  }
  if (hasName) {
    _text(doc, region.name!, centerX - nameW / 2, top, 90, group);
  }
}

void _addRegionLabel(
  SceneDoc doc,
  MapPlan plan,
  Floor floor,
  Region region,
  double ox,
  _FloorLayers layers,
) {
  final cell = plan.cell;
  if (!region.showLabel) {
    return;
  }
  final group = _groups(layers, layers.region(region));
  final hasName = region.name != null && region.name!.isNotEmpty;
  final room = Box(
    ox + region.x * cell,
    region.y * cell,
    ox + (region.x + region.w) * cell,
    (region.y + region.h) * cell,
  );
  final roomW = room.x1 - room.x0;
  final roomH = room.y1 - room.y0;
  // 小房间按可用宽度/高度自动缩小字号
  final nameFs = hasName
      ? _fitLabelFont(region.name!, 90, roomW, roomH, 16.0)
      : 0.0;
  final idFs = region.showId
      ? _fitLabelFont(region.id, 120, roomW, roomH, 16.0)
      : 0.0;
  final nameW = hasName ? _textWidthPx(region.name!, nameFs) : 0.0;
  final idW = region.showId ? _textWidthPx(region.id, idFs) : 0.0;
  final nameH = nameFs * 1.15;
  final idH = idFs * 1.15;
  final gap = region.showId && hasName ? 10.0 : 0.0;
  final blockW = math.max(nameW, idW);
  final blockH = (region.showId ? idH : 0.0) + gap + (hasName ? nameH : 0.0);
  if (blockW <= 0 || blockH <= 0) {
    return;
  }
  final anchor = _pickLabelCenter(
    room,
    blockW,
    blockH,
    _labelObstacles(plan, floor, region, ox),
    cell,
  );
  final left = anchor.x - blockW / 2;
  var top = anchor.y - blockH / 2;
  if (region.showId) {
    _text(doc, region.id, left + (blockW - idW) / 2, top, idFs, group);
    top += idH + gap;
  }
  if (hasName) {
    _text(doc, region.name!, left + (blockW - nameW) / 2, top, nameFs, group);
  }
}

double _textWidthPx(String text, double fs) {
  var width = 0.0;
  for (final code in text.codeUnits) {
    width += code < 128 ? fs * 0.62 : fs;
  }
  return width;
}

/// 在不超过基准字号的前提下，把文字缩进房间可用范围。
double _fitLabelFont(
  String text,
  double base,
  double roomW,
  double roomH,
  double margin,
) {
  if (text.isEmpty) {
    return base;
  }
  var units = 0.0;
  for (final code in text.codeUnits) {
    units += code < 128 ? 0.62 : 1.0;
  }
  var fs = base;
  final maxW = roomW - margin * 2;
  final maxH = roomH - margin * 2;
  if (units > 0 && maxW > 0) {
    fs = math.min(fs, maxW / units);
  }
  if (maxH > 0) {
    fs = math.min(fs, maxH / 1.15);
  }
  return fs.clamp(36.0, base);
}

/// 标签避让障碍：陈设（矩形/圆/多边形）、楼梯与门扇开启范围。
class _Obstacle {
  final Box? box;
  final List<Pt>? polygon;

  const _Obstacle.box(Box this.box) : polygon = null;
  const _Obstacle.polygon(List<Pt> this.polygon) : box = null;

  bool blocks(Box label, double pad) {
    if (box != null) {
      return label.hits(box!, pad);
    }
    return boxIntersectsPolygon(label, polygon!, pad);
  }
}

List<_Obstacle> _labelObstacles(
  MapPlan plan,
  Floor floor,
  Region region,
  double ox,
) {
  final cell = plan.cell;
  final out = <_Obstacle>[];
  // 其它区域（含叠套的小隔间）视为禁区，避免标签跨到邻室或穿墙
  for (final other in floor.regions) {
    if (other.id == region.id || other.groupName == region.groupName) {
      continue;
    }
    if (other.polygon != null) {
      var minX = double.infinity;
      var minY = double.infinity;
      var maxX = double.negativeInfinity;
      var maxY = double.negativeInfinity;
      for (final p in other.polygon!) {
        final x = ox + p.x * cell;
        final y = p.y * cell;
        minX = math.min(minX, x);
        minY = math.min(minY, y);
        maxX = math.max(maxX, x);
        maxY = math.max(maxY, y);
      }
      out.add(_Obstacle.box(Box(minX, minY, maxX, maxY)));
    } else {
      final x0 = ox + other.x * cell;
      final y0 = other.y * cell;
      out.add(_Obstacle.box(
        Box(x0, y0, x0 + other.w * cell, y0 + other.h * cell),
      ));
    }
  }
  for (final f in floor.fixtures) {
    if (f.polygon != null && f.polygon!.isNotEmpty) {
      out.add(_Obstacle.polygon(
        f.polygon!.map<Pt>((p) => Pt(ox + p.x * cell, p.y * cell)).toList(),
      ));
    } else {
      final x0 = ox + f.x * cell;
      final y0 = f.y * cell;
      out.add(_Obstacle.box(Box(x0, y0, x0 + f.w * cell, y0 + f.h * cell)));
    }
  }
  for (final s in floor.stairs) {
    final x0 = ox + s.x * cell;
    final y0 = s.y * cell;
    out.add(_Obstacle.box(Box(x0, y0, x0 + s.w * cell, y0 + s.h * cell)));
  }
  out.addAll(_doorSwingObstacles(plan, floor, ox));
  return out;
}

List<_Obstacle> _doorSwingObstacles(MapPlan plan, Floor floor, double ox) {
  final cell = plan.cell;
  final out = <_Obstacle>[];
  for (final region in floor.regions) {
    if (region.polygon != null) {
      continue;
    }
    final x0 = ox + region.x * cell;
    final y0 = region.y * cell;
    final x1 = x0 + region.w * cell;
    final y1 = y0 + region.h * cell;
    for (final door in region.doors) {
      if (door.open) {
        continue;
      }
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
      final dir = _unit(p0, p1);
      final length = _dist(p0, p1);
      final half = door.width * cell / 2;
      final ta = (door.at * length - half).clamp(0.0, length);
      final tb = (door.at * length + half).clamp(0.0, length);
      var a = _along(p0, dir, ta);
      var b = _along(p0, dir, tb);
      if (door.recess > 0) {
        final d = door.recess * cell;
        final sh = Pt(inward.x * d, inward.y * d);
        a = Pt(a.x + sh.x, a.y + sh.y);
        b = Pt(b.x + sh.x, b.y + sh.y);
      }
      final swing = door.inward ? inward : Pt(-inward.x, -inward.y);
      void addLeaf(Pt hinge, Pt closed, double radius) {
        final t1 = Pt(hinge.x + closed.x * radius, hinge.y + closed.y * radius);
        final t2 = Pt(t1.x + swing.x * radius, t1.y + swing.y * radius);
        final t3 = Pt(hinge.x + swing.x * radius, hinge.y + swing.y * radius);
        final xs = <double>[hinge.x, t1.x, t2.x, t3.x];
        final ys = <double>[hinge.y, t1.y, t2.y, t3.y];
        out.add(_Obstacle.box(Box(
          xs.reduce(math.min),
          ys.reduce(math.min),
          xs.reduce(math.max),
          ys.reduce(math.max),
        )));
      }

      if (door.doubleLeaf) {
        final near = door.hinge == DoorHinge.near;
        final hA = near ? a : b;
        final hB = near ? b : a;
        final cA = near ? dir : Pt(-dir.x, -dir.y);
        final cB = Pt(-cA.x, -cA.y);
        final r = (tb - ta) / 2;
        addLeaf(hA, cA, r);
        addLeaf(hB, cB, r);
      } else {
        final near = door.hinge == DoorHinge.near;
        final hinge = near ? a : b;
        final closed = near ? dir : Pt(-dir.x, -dir.y);
        addLeaf(hinge, closed, tb - ta);
      }
    }
  }
  return out;
}

/// 在区域中心附近寻找不被陈设、楼梯、门弧占据的空白位置放置区域名。
Pt _pickLabelCenter(
  Box room,
  double w,
  double h,
  List<_Obstacle> obstacles,
  double cell,
) {
  const double margin = 16.0;
  final cx = (room.x0 + room.x1) / 2;
  final cy = (room.y0 + room.y1) / 2;
  final offsets = <Pt>[];
  for (var ix = -10; ix <= 10; ix++) {
    for (var iy = -10; iy <= 10; iy++) {
      offsets.add(Pt(ix * 0.3 * cell, iy * 0.3 * cell));
    }
  }
  offsets.sort((a, b) {
    final da = a.x * a.x + a.y * a.y;
    final db = b.x * b.x + b.y * b.y;
    return da.compareTo(db);
  });
  for (final off in offsets) {
    final box = Box(
      cx + off.x - w / 2,
      cy + off.y - h / 2,
      cx + off.x + w / 2,
      cy + off.y + h / 2,
    );
    if (box.x0 < room.x0 + margin ||
        box.x1 > room.x1 - margin ||
        box.y0 < room.y0 + margin ||
        box.y1 > room.y1 - margin) {
      continue;
    }
    var blocked = false;
    for (final obstacle in obstacles) {
      if (obstacle.blocks(box, 8.0)) {
        blocked = true;
        break;
      }
    }
    if (!blocked) {
      return Pt(cx + off.x, cy + off.y);
    }
  }
  return Pt(cx, cy);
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
  _FloorLayers layers,
) {
  if (door.open) {
    return;
  }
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

  final group = _groups(layers, layers.region(region));
  final dir = _unit(p0, p1);
  final length = _dist(p0, p1);
  final half = door.width * cell / 2;
  final ta = (door.at * length - half).clamp(0.0, length);
  final tb = (door.at * length + half).clamp(0.0, length);
  final outerA = _along(p0, dir, ta);
  final outerB = _along(p0, dir, tb);
  var a = outerA;
  var b = outerB;
  if (door.recess > 0) {
    final depth = door.recess * cell;
    final shift = Pt(inward.x * depth, inward.y * depth);
    final innerA = Pt(outerA.x + shift.x, outerA.y + shift.y);
    final innerB = Pt(outerB.x + shift.x, outerB.y + shift.y);
    final wallGroup = plan.wallGrouping == WallGrouping.region
        ? group
        : _groups(layers, layers.structure);
    _line(doc, <Pt>[outerA, innerA], wallColor, plan.wallWidth, wallGroup);
    _line(doc, <Pt>[outerB, innerB], wallColor, plan.wallWidth, wallGroup);
    a = innerA;
    b = innerB;
  }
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
  List<Map<String, String>> group,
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
  List<Map<String, String>> group, {
  int? seed,
}) {
  if (points.length < 2) {
    return;
  }
  doc.nodes.add(<String, dynamic>{
    'type': 'line',
    'points': points.map<List<double>>((p) => <double>[p.x, p.y]).toList(),
    'stroke': color,
    'sw': width,
    'group': group,
    if (seed != null) 'seed': seed,
  });
}

void _text(
  SceneDoc doc,
  String text,
  double x,
  double y,
  double fs,
  List<Map<String, String>> group,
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

  /// 非空时只扣除该组的墙线，用于同组相邻区域的内部共边。
  final String? group;

  _Opening(this.horizontal, this.coord, this.a, this.b, {this.group});
}

/// 区域边，带所属组名，用于识别同组相邻区域的内部共边。
class _Edge {
  final bool horizontal;
  final double coord;
  final double a;
  final double b;
  final String group;

  _Edge(this.horizontal, this.coord, this.a, this.b, this.group);
}

/// 同组两个区域重叠的边界不画，用来拼 L 形房间。
List<_Opening> _sharedEdgesSameGroup(List<_Edge> edges) {
  final out = <_Opening>[];
  for (var i = 0; i < edges.length; i++) {
    for (var j = i + 1; j < edges.length; j++) {
      final e1 = edges[i];
      final e2 = edges[j];
      if (e1.group != e2.group) {
        continue;
      }
      if (e1.horizontal != e2.horizontal) {
        continue;
      }
      if ((e1.coord - e2.coord).abs() > 0.01) {
        continue;
      }
      final a = math.max(e1.a, e2.a);
      final b = math.min(e1.b, e2.b);
      if (b - a > 0.5) {
        out.add(_Opening(e1.horizontal, e1.coord, a, b, group: e1.group));
      }
    }
  }
  return out;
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
