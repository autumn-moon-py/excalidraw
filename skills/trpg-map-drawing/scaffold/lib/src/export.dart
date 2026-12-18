import 'dart:convert';
import 'dart:io';

import 'builder.dart';
import 'checks.dart';
import 'model.dart';
import 'preview.dart';

/// 输出 `<basePath>.json`（给 wb build）与预览 PNG，返回 basePath。
/// 预览同时输出整张 `<basePath>.png` 与逐层 `<basePath>-<楼层>.png`。
String exportPlan(MapPlan plan, String basePath) {
  final doc = buildScene(plan);
  final issues = checkScene(doc, plan);
  if (issues.isEmpty) {
    stdout.writeln('布局自检通过：无陈设重叠、无墙线/门弧穿模、无标签被覆盖');
  } else {
    for (final issue in issues) {
      stderr.writeln('布局警告: $issue');
    }
    stderr.writeln('布局自检发现 ${issues.length} 项问题，请先处理');
  }
  final nodes = doc.nodes
      .map((node) => Map<String, dynamic>.from(node)..remove('floor'))
      .toList();
  final spec = <String, dynamic>{
    'background': '#ffffff',
    'grid': plan.cell,
    'nodes': nodes,
  };
  final file = File('$basePath.json');
  file.parent.createSync(recursive: true);
  file.writeAsStringSync(const JsonEncoder.withIndent('  ').convert(spec));
  writePreview(doc, plan, '$basePath.png');
  for (final floor in plan.floors) {
    writePreview(doc, plan, '$basePath-${floor.name}.png', floor: floor.name);
  }
  return basePath;
}
