/// 布局自检：陈设重叠、墙线/门弧穿模、区域名被陈设覆盖。
library trpg_map_gen.checks;

import 'dart:math' as math;

import 'builder.dart';
import 'geom.dart';
import 'model.dart';

class _Shape {
  final String floor;
  final String label;
  final Box? box;
  final List<Pt>? polygon;

  const _Shape.box(this.floor, this.label, Box this.box) : polygon = null;
  const _Shape.poly(this.floor, this.label, List<Pt> this.polygon) : box = null;

  bool contains(Pt p, double inset) {
    if (box != null) {
      return box!.contains(p, inset);
    }
    return pointInPolygon(p, polygon!);
  }
}

class _LineItem {
  final String floor;
  final String kind;
  final List<Pt> points;

  const _LineItem(this.floor, this.kind, this.points);
}

class _TextItem {
  final String floor;
  final String text;
  final Box box;

  const _TextItem(this.floor, this.text, this.box);
}

/// 返回发现的布局问题描述，空列表表示自检通过。
List<String> checkScene(SceneDoc doc, MapPlan plan) {
  final cell = plan.cell;
  final issues = <String>[];
  final floorOffset = <String, double>{};
  var maxWidth = 0.0;
  for (final floor in plan.floors) {
    if (floor.width > maxWidth) maxWidth = floor.width;
  }
  final stride = maxWidth * cell + plan.gap * cell;
  for (var i = 0; i < plan.floors.length; i++) {
    floorOffset[plan.floors[i].name] = i * stride;
  }

  String describe(String floor, double x, double y) {
    final ox = floorOffset[floor] ?? 0.0;
    return '${floor.isEmpty ? '' : '[$floor] '}'
        '(${(x - ox) / cell}x${y / cell})';
  }

  final fixtures = <_Shape>[];
  final lines = <_LineItem>[];
  final texts = <_TextItem>[];

  for (final node in doc.nodes) {
    final type = node['type'];
    final floor = node['floor'] as String? ?? '';
    if (type == 'line') {
      final stroke = node['stroke'] as String?;
      final fill = node['fill'] as String?;
      final raw = (node['points'] as List).cast<List>();
      final pts = raw
          .map((p) => Pt((p[0] as num).toDouble(), (p[1] as num).toDouble()))
          .toList();
      if (pts.length < 2) {
        continue;
      }
      if (fill == fixtureFill && stroke == fixtureColor && pts.length >= 4) {
        final poly = pts.sublist(0, pts.length - 1);
        fixtures.add(_Shape.poly(
          floor,
          '多边形陈设 ${describe(floor, pts.first.x, pts.first.y)}',
          poly,
        ));
      } else if (stroke == wallColor) {
        lines.add(_LineItem(floor, '墙体', pts));
      } else if (stroke == doorColor) {
        lines.add(_LineItem(floor, '门弧', pts));
      }
    } else if (type == 'rect' || type == 'ellipse') {
      if (node['fill'] != fixtureFill) {
        continue;
      }
      final x = (node['x'] as num).toDouble();
      final y = (node['y'] as num).toDouble();
      final w = (node['w'] as num).toDouble();
      final h = (node['h'] as num).toDouble();
      final kind = type == 'ellipse' ? '圆形陈设' : '矩形陈设';
      fixtures.add(_Shape.box(
        floor,
        '$kind ${describe(floor, x, y)}',
        Box(x, y, x + w, y + h),
      ));
    } else if (type == 'text') {
      final x = (node['x'] as num).toDouble();
      final y = (node['y'] as num).toDouble();
      final fs = (node['fs'] as num?)?.toDouble() ?? 90.0;
      final text = node['text'] as String;
      final w = _textWidthPx(text, fs);
      texts.add(_TextItem(floor, text, Box(x, y, x + w, y + fs * 1.15)));
    }
  }

  // 1. 陈设两两重叠
  for (var i = 0; i < fixtures.length; i++) {
    for (var j = i + 1; j < fixtures.length; j++) {
      final a = fixtures[i];
      final b = fixtures[j];
      if (a.floor != b.floor) {
        continue;
      }
      if (_overlap(a, b, 1.0)) {
        issues.add('陈设重叠: ${a.label} 与 ${b.label}');
      }
    }
  }

  // 2. 墙线 / 门弧穿入陈设
  for (final line in lines) {
    for (final fixture in fixtures) {
      if (line.floor != fixture.floor) {
        continue;
      }
      if (_polylineHitsShape(line.points, fixture)) {
        issues.add('${line.kind}穿过陈设: ${fixture.label}');
      }
    }
  }

  // 3. 区域名文本与陈设重叠（陈设后绘制会盖住文字）
  for (final item in texts) {
    for (final fixture in fixtures) {
      if (item.floor != fixture.floor) {
        continue;
      }
      if (_overlap(
        _Shape.box(item.floor, '', item.box),
        fixture,
        1.0,
      )) {
        issues.add('区域名被陈设覆盖: "${item.text}" 与 ${fixture.label}');
      }
    }
  }

  return issues;
}

bool _overlap(_Shape a, _Shape b, double tol) {
  if (a.box != null && b.box != null) {
    final ba = a.box!;
    final bb = b.box!;
    final ox = math.min(ba.x1, bb.x1) - math.max(ba.x0, bb.x0);
    final oy = math.min(ba.y1, bb.y1) - math.max(ba.y0, bb.y0);
    return ox > tol && oy > tol;
  }
  if (a.box != null && b.polygon != null) {
    return boxIntersectsPolygon(a.box!, b.polygon!, -tol);
  }
  if (a.polygon != null && b.box != null) {
    return boxIntersectsPolygon(b.box!, a.polygon!, -tol);
  }
  return polygonsIntersect(a.polygon!, b.polygon!);
}

bool _polylineHitsShape(List<Pt> points, _Shape shape) {
  for (var i = 0; i + 1 < points.length; i++) {
    final a = points[i];
    final b = points[i + 1];
    final dx = b.x - a.x;
    final dy = b.y - a.y;
    final len = math.sqrt(dx * dx + dy * dy);
    final steps = math.max(1, (len / 15).ceil());
    for (var k = 0; k <= steps; k++) {
      final t = k / steps;
      final p = Pt(a.x + dx * t, a.y + dy * t);
      if (shape.contains(p, 1.0)) {
        return true;
      }
    }
  }
  return false;
}

double _textWidthPx(String text, double fs) {
  var width = 0.0;
  for (final code in text.codeUnits) {
    width += code < 128 ? fs * 0.62 : fs;
  }
  return width;
}
