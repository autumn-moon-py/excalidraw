import 'dart:io';

import 'package:trpg_map_gen/trpg_map_gen.dart';

const String _usage = '''mapgen - 跑团地图计划生成器

用法:
  mapgen <计划.json> [-o <输出前缀>] [--hide <楼层/图层>]... [--preview-suffix <后缀>]

说明:
  读取 JSON 计划文件，写出 <输出前缀>.json（供 wb build）、整图 <输出前缀>.png
  与逐层 <输出前缀>-<楼层>.png。省略 -o 时输出前缀取计划文件去掉 .json 的路径。

选项:
  --hide <楼层/图层>       预览时隐藏指定房间图层，可重复；只写图层名时跨楼层匹配
  --preview-suffix <后缀>  预览 PNG 文件名追加 -<后缀>，便于同时输出隐藏对比图

示例:
  mapgen plans/酒吧.json -o out/酒吧
  mapgen plans/酒吧.json -o out/酒吧 --hide 1F/会议室 --preview-suffix 隐藏
  wb build out/酒吧.json -o out/酒吧.excalidraw --force
  wb validate out/酒吧.excalidraw --compact''';

void main(List<String> args) {
  if (args.isEmpty) {
    stdout.writeln(_usage);
    exit(1);
  }
  if (args.contains('-h') || args.contains('--help')) {
    stdout.writeln(_usage);
    return;
  }
  String? planPath;
  String? basePath;
  String previewSuffix = '';
  final hide = <String>[];
  for (var i = 0; i < args.length; i++) {
    final arg = args[i];
    if (arg == '-o' || arg == '--out') {
      i++;
      if (i >= args.length) {
        stderr.writeln('错误: $arg 需要一个输出前缀');
        exit(1);
      }
      basePath = args[i];
    } else if (arg == '--hide') {
      i++;
      if (i >= args.length) {
        stderr.writeln('错误: --hide 需要一个图层名（如 1F/会议室）');
        exit(1);
      }
      hide.add(args[i]);
    } else if (arg == '--preview-suffix') {
      i++;
      if (i >= args.length) {
        stderr.writeln('错误: --preview-suffix 需要一个后缀');
        exit(1);
      }
      previewSuffix = args[i];
    } else if (arg.startsWith('-')) {
      stderr.writeln('错误: 未知参数 $arg');
      exit(1);
    } else if (planPath == null) {
      planPath = arg;
    } else {
      stderr.writeln('错误: 多余的参数 $arg');
      exit(1);
    }
  }
  if (planPath == null) {
    stderr.writeln('错误: 缺少计划文件路径');
    exit(1);
  }
  try {
    final plan = loadPlanFile(planPath);
    final base = basePath ?? _defaultBase(planPath);
    exportPlan(plan, base, hide: hide, previewSuffix: previewSuffix);
    stdout.writeln('已生成 $base.json、$base.png 与逐层 PNG');
    stdout.writeln('下一步: wb build $base.json -o $base.excalidraw --force');
  } on FormatException catch (e) {
    stderr.writeln('错误: ${e.message}');
    exit(1);
  } on FileSystemException catch (e) {
    final path = e.path == null ? '' : ' ${e.path}';
    stderr.writeln('错误: ${e.message}$path');
    exit(1);
  }
}

String _defaultBase(String planPath) {
  if (planPath.toLowerCase().endsWith('.json')) {
    return planPath.substring(0, planPath.length - 5);
  }
  return planPath;
}
