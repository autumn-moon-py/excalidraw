import 'dart:convert';
import 'dart:io';

import 'builder.dart';
import 'model.dart';
import 'preview.dart';

/// 输出 `<basePath>.json`（给 wb build）与 `<basePath>.png`（预览），返回 basePath。
String exportPlan(MapPlan plan, String basePath) {
  final doc = buildScene(plan);
  final spec = <String, dynamic>{
    'background': '#ffffff',
    'grid': plan.cell,
    'nodes': doc.nodes,
  };
  final file = File('$basePath.json');
  file.parent.createSync(recursive: true);
  file.writeAsStringSync(const JsonEncoder.withIndent('  ').convert(spec));
  writePreview(doc, plan, '$basePath.png');
  return basePath;
}
