import 'dart:io';
import 'dart:math' as math;
import 'dart:typed_data';

import 'builder.dart';
import 'cjk_glyphs.dart';
import 'model.dart';
import 'png.dart';

/// 渲染 PNG 预览。只画几何与数字编号，中文名以 spec JSON 为准。
/// 指定 [floor] 时只渲染该层节点；[hide] 按 `图层名` 或 `楼层/图层名`
/// 隐藏部分房间，仅影响预览 PNG，边界仍按完整楼层计算便于对比。
void writePreview(
  SceneDoc doc,
  MapPlan plan,
  String path, {
  String? floor,
  List<String> hide = const <String>[],
}) {
  final floorNodes = floor == null
      ? doc.nodes
      : doc.nodes.where((node) => node['floor'] == floor).toList();
  if (floorNodes.isEmpty) {
    return;
  }
  final nodes = hide.isEmpty
      ? floorNodes
      : floorNodes.where((node) => !_isHidden(node, hide)).toList();
  if (nodes.isEmpty) {
    return;
  }
  final boundsNodes = hide.isEmpty ? nodes : floorNodes;

  var minX = double.infinity;
  var minY = double.infinity;
  var maxX = double.negativeInfinity;
  var maxY = double.negativeInfinity;

  for (final node in boundsNodes) {
    final type = node['type'];
    if (type == 'line') {
      final sw = (node['sw'] as num?)?.toDouble() ?? 2;
      for (final point in (node['points'] as List).cast<List>()) {
        final x = (point[0] as num).toDouble();
        final y = (point[1] as num).toDouble();
        minX = math.min(minX, x - sw / 2);
        minY = math.min(minY, y - sw / 2);
        maxX = math.max(maxX, x + sw / 2);
        maxY = math.max(maxY, y + sw / 2);
      }
    } else if (type == 'text') {
      final x = (node['x'] as num).toDouble();
      final y = (node['y'] as num).toDouble();
      final fs = (node['fs'] as num?)?.toDouble() ?? 90;
      minX = math.min(minX, x);
      minY = math.min(minY, y);
      maxX = math.max(maxX, x + _textWidth(node['text'] as String, fs));
      maxY = math.max(maxY, y + fs * 1.2);
    } else if (type == 'rect' || type == 'ellipse') {
      final x = (node['x'] as num).toDouble();
      final y = (node['y'] as num).toDouble();
      final w = (node['w'] as num).toDouble();
      final h = (node['h'] as num).toDouble();
      minX = math.min(minX, x);
      minY = math.min(minY, y);
      maxX = math.max(maxX, x + w);
      maxY = math.max(maxY, y + h);
    }
  }

  if (!minX.isFinite) {
    return;
  }

  const margin = 80.0;
  var scale = plan.previewScale.clamp(0.05, 1.0);
  final contentWidth = (maxX - minX) + margin * 2;
  final contentHeight = (maxY - minY) + margin * 2;
  final longest = math.max(contentWidth, contentHeight) * scale;
  if (longest > 8000) {
    scale *= 8000 / longest;
  }
  final width = (contentWidth * scale).ceil().clamp(1, 8000);
  final height = (contentHeight * scale).ceil().clamp(1, 8000);

  final raster = Raster(width, height);
  Offset map(double x, double y) {
    return Offset((x - minX + margin) * scale, (y - minY + margin) * scale);
  }

  for (final node in nodes) {
    final type = node['type'];
    if (type == 'line') {
      final color = _parseColor(node['stroke'] as String?);
      final sw = ((node['sw'] as num?)?.toDouble() ?? 2) * scale;
      final points = (node['points'] as List).cast<List>();
      if (node['fill'] != null && points.length >= 3) {
        final fill = _parseColor(node['fill'] as String?);
        final poly = points
            .map((p) => map(
                  (p[0] as num).toDouble(),
                  (p[1] as num).toDouble(),
                ))
            .toList();
        _fillPolygon(raster, poly, fill);
      }
      for (var i = 0; i + 1 < points.length; i++) {
        final a = map(
          (points[i][0] as num).toDouble(),
          (points[i][1] as num).toDouble(),
        );
        final b = map(
          (points[i + 1][0] as num).toDouble(),
          (points[i + 1][1] as num).toDouble(),
        );
        raster.line(a.x, a.y, b.x, b.y, color, sw);
      }
    } else if (type == 'text') {
      final color = _parseColor(node['stroke'] as String?);
      final fs = ((node['fs'] as num?)?.toDouble() ?? 90) * scale;
      final pos = map(
        (node['x'] as num).toDouble(),
        (node['y'] as num).toDouble(),
      );
      _drawText(raster, node['text'] as String, pos.x, pos.y, fs, color);
    } else if (type == 'rect') {
      final color = _parseColor(node['stroke'] as String?);
      final fill = _parseColor(node['fill'] as String?);
      final sw = ((node['sw'] as num?)?.toDouble() ?? 2) * scale;
      final a = map(
        (node['x'] as num).toDouble(),
        (node['y'] as num).toDouble(),
      );
      final w = (node['w'] as num).toDouble() * scale;
      final h = (node['h'] as num).toDouble() * scale;
      if (fill != 0x1e1e1e) {
        raster.fillRect(a.x, a.y, w, h, fill);
      }
      raster.line(a.x, a.y, a.x + w, a.y, color, sw);
      raster.line(a.x, a.y + h, a.x + w, a.y + h, color, sw);
      raster.line(a.x, a.y, a.x, a.y + h, color, sw);
      raster.line(a.x + w, a.y, a.x + w, a.y + h, color, sw);
    } else if (type == 'ellipse') {
      final color = _parseColor(node['stroke'] as String?);
      final fill = _parseColor(node['fill'] as String?);
      final sw = ((node['sw'] as num?)?.toDouble() ?? 2) * scale;
      final a = map(
        (node['x'] as num).toDouble(),
        (node['y'] as num).toDouble(),
      );
      final w = (node['w'] as num).toDouble() * scale;
      final h = (node['h'] as num).toDouble() * scale;
      final cx = a.x + w / 2;
      final cy = a.y + h / 2;
      final rx = w / 2;
      final ry = h / 2;
      if (fill != 0x1e1e1e) {
        raster.fillEllipse(cx, cy, rx, ry, fill);
      }
      raster.strokeEllipse(cx, cy, rx, ry, color, sw);
    }
  }

  File(path).parent.createSync(recursive: true);
  File(path)
      .writeAsBytesSync(encodePng(raster.width, raster.height, raster.data));
}

class Offset {
  final double x;
  final double y;

  const Offset(this.x, this.y);
}

bool _isHidden(Map<String, dynamic> node, List<String> patterns) {
  final raw = node['group'];
  if (raw is! List || raw.isEmpty) {
    return false;
  }
  final groups = raw.whereType<Map>().toList();
  if (groups.isEmpty) {
    return false;
  }
  final layer = groups.first;
  final floorGroup = groups.length > 1 ? groups[1] : null;
  final layerName = (layer['name'] as String?) ?? '';
  final layerId = (layer['id'] as String?) ?? '';
  final dash = layerId.indexOf('-');
  final layerKey = dash >= 0 ? layerId.substring(dash + 1) : layerId;
  final floorName = floorGroup == null
      ? ''
      : ((floorGroup['name'] as String?) ?? '');
  final floorId = floorGroup == null
      ? ''
      : ((floorGroup['id'] as String?) ?? '');
  for (final pattern in patterns) {
    final value = pattern.trim();
    if (value.isEmpty) {
      continue;
    }
    final slash = value.indexOf('/');
    if (slash >= 0) {
      final floorPart = value.substring(0, slash).trim();
      final layerPart = value.substring(slash + 1).trim();
      final floorMatch = floorPart.isEmpty ||
          floorPart == floorName ||
          floorPart == floorId;
      if (!floorMatch) {
        continue;
      }
      if (layerPart == '*' ||
          layerPart == layerName ||
          layerPart == layerId ||
          layerPart == layerKey) {
        return true;
      }
    } else if (value == layerName ||
        value == layerId ||
        value == layerKey) {
      return true;
    }
  }
  return false;
}

void _fillPolygon(Raster raster, List<Offset> pts, int color) {
  if (pts.length < 3) {
    return;
  }
  var minY = pts.first.y;
  var maxY = pts.first.y;
  for (final p in pts) {
    minY = math.min(minY, p.y);
    maxY = math.max(maxY, p.y);
  }
  final y0 = minY.floor().clamp(0, raster.height);
  final y1 = maxY.ceil().clamp(0, raster.height);
  for (var y = y0; y < y1; y++) {
    final sy = y + 0.5;
    final xs = <double>[];
    for (var i = 0; i < pts.length; i++) {
      final a = pts[i];
      final b = pts[(i + 1) % pts.length];
      if ((a.y <= sy && b.y > sy) || (b.y <= sy && a.y > sy)) {
        final t = (sy - a.y) / (b.y - a.y);
        xs.add(a.x + (b.x - a.x) * t);
      }
    }
    xs.sort();
    for (var i = 0; i + 1 < xs.length; i += 2) {
      final left = xs[i];
      final right = xs[i + 1];
      if (right > left) {
        raster.fillRect(left, y.toDouble(), right - left, 1, color);
      }
    }
  }
}

double _textWidth(String text, double fs) {
  var width = 0.0;
  for (final code in text.codeUnits) {
    width += code < 128 ? fs * 0.62 : fs;
  }
  return width;
}

int _parseColor(String? hex) {
  if (hex == null || hex.isEmpty) {
    return 0x1e1e1e;
  }
  final value = int.tryParse(hex.replaceFirst('#', ''), radix: 16);
  return value ?? 0x1e1e1e;
}

const Map<String, List<String>> _digitGlyphs = <String, List<String>>{
  '0': <String>['01110', '10001', '10011', '10101', '11001', '10001', '01110'],
  '1': <String>['00100', '01100', '00100', '00100', '00100', '00100', '01110'],
  '2': <String>['01110', '10001', '00001', '00010', '00100', '01000', '11111'],
  '3': <String>['11110', '00001', '00001', '01110', '00001', '00001', '11110'],
  '4': <String>['00010', '00110', '01010', '10010', '11111', '00010', '00010'],
  '5': <String>['11111', '10000', '11110', '00001', '00001', '10001', '01110'],
  '6': <String>['00110', '01000', '10000', '11110', '10001', '10001', '01110'],
  '7': <String>['11111', '00001', '00010', '00100', '01000', '01000', '01000'],
  '8': <String>['01110', '10001', '10001', '01110', '10001', '10001', '01110'],
  '9': <String>['01110', '10001', '10001', '01111', '00001', '00010', '01100'],
};

void _drawText(
  Raster raster,
  String text,
  double x,
  double y,
  double fs,
  int color,
) {
  var cursor = x;
  for (final rune in text.runes) {
    final ch = String.fromCharCode(rune);
    final glyph = _digitGlyphs[ch];
    if (glyph != null) {
      final cell = math.max(1.0, fs / 9);
      for (var row = 0; row < glyph.length; row++) {
        for (var col = 0; col < glyph[row].length; col++) {
          if (glyph[row][col] == '1') {
            raster.fillRect(
              cursor + col * cell,
              y + row * cell,
              cell,
              cell,
              color,
            );
          }
        }
      }
      cursor += cell * 6;
      continue;
    }
    final cjk = cjkGlyphs[ch];
    if (cjk != null) {
      final cell = math.max(1.0, fs / 16);
      for (var row = 0; row < cjk.length; row++) {
        for (var col = 0; col < cjk[row].length; col++) {
          if (cjk[row][col] == '1') {
            raster.fillRect(
              cursor + col * cell,
              y + row * cell,
              cell + 0.5,
              cell + 0.5,
              color,
            );
          }
        }
      }
      cursor += fs;
    }
  }
}

class Raster {
  final int width;
  final int height;
  final Uint8List data;

  Raster(this.width, this.height) : data = Uint8List(width * height * 4) {
    fill(0xffffff);
  }

  void fill(int color) {
    final r = (color >> 16) & 0xFF;
    final g = (color >> 8) & 0xFF;
    final b = color & 0xFF;
    for (var i = 0; i < data.length; i += 4) {
      data[i] = r;
      data[i + 1] = g;
      data[i + 2] = b;
      data[i + 3] = 255;
    }
  }

  void fillRect(double x, double y, double w, double h, int color) {
    final x0 = x.floor().clamp(0, width);
    final y0 = y.floor().clamp(0, height);
    final x1 = (x + w).ceil().clamp(0, width);
    final y1 = (y + h).ceil().clamp(0, height);
    final r = (color >> 16) & 0xFF;
    final g = (color >> 8) & 0xFF;
    final b = color & 0xFF;
    for (var py = y0; py < y1; py++) {
      var index = (py * width + x0) * 4;
      for (var px = x0; px < x1; px++) {
        data[index] = r;
        data[index + 1] = g;
        data[index + 2] = b;
        data[index + 3] = 255;
        index += 4;
      }
    }
  }

  void line(
    double x1,
    double y1,
    double x2,
    double y2,
    int color,
    double thickness,
  ) {
    final t = math.max(1.0, thickness);
    if ((y1 - y2).abs() < 0.5) {
      final left = math.min(x1, x2) - t / 2;
      final right = math.max(x1, x2) + t / 2;
      fillRect(left, y1 - t / 2, right - left, t, color);
      return;
    }
    if ((x1 - x2).abs() < 0.5) {
      final top = math.min(y1, y2) - t / 2;
      final bottom = math.max(y1, y2) + t / 2;
      fillRect(x1 - t / 2, top, t, bottom - top, color);
      return;
    }
    final steps =
        math.max((x2 - x1).abs(), (y2 - y1).abs()).ceil().clamp(1, 200000);
    for (var i = 0; i <= steps; i++) {
      final k = i / steps;
      final x = x1 + (x2 - x1) * k;
      final y = y1 + (y2 - y1) * k;
      fillRect(x - t / 2, y - t / 2, t, t, color);
    }
  }

  void fillEllipse(double cx, double cy, double rx, double ry, int color) {
    if (rx <= 0 || ry <= 0) {
      return;
    }
    final y0 = (cy - ry).floor().clamp(0, height);
    final y1 = (cy + ry).ceil().clamp(0, height);
    for (var y = y0; y < y1; y++) {
      final dy = (y + 0.5 - cy) / ry;
      if (dy.abs() >= 1) {
        continue;
      }
      final half = rx * math.sqrt(1 - dy * dy);
      fillRect(cx - half, y.toDouble(), half * 2, 1, color);
    }
  }

  void strokeEllipse(double cx, double cy, double rx, double ry, int color, double thickness) {
    if (rx <= 0 || ry <= 0) {
      return;
    }
    const steps = 72;
    var prevX = cx + rx;
    var prevY = cy;
    for (var i = 1; i <= steps; i++) {
      final angle = 2 * math.pi * i / steps;
      final x = cx + math.cos(angle) * rx;
      final y = cy + math.sin(angle) * ry;
      line(prevX, prevY, x, y, color, thickness);
      prevX = x;
      prevY = y;
    }
  }
}
