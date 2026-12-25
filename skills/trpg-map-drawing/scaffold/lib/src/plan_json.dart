/// JSON 计划文件解析：把 MapPlan JSON 转成模型对象。
library trpg_map_gen.plan_json;

import 'dart:convert';
import 'dart:io';

import 'model.dart';

/// 读取并解析 [path] 指向的计划 JSON 文件。
MapPlan loadPlanFile(String path) {
  final String source;
  try {
    source = File(path).readAsStringSync();
  } on FileSystemException catch (e) {
    throw FormatException('读取计划文件失败 $path: ${e.message}');
  }
  return parsePlan(source);
}

/// 解析计划 JSON 文本；结构或字段不合法时抛出带路径的 [FormatException]。
MapPlan parsePlan(String source) {
  final Object? decoded;
  try {
    decoded = jsonDecode(source);
  } on FormatException catch (e) {
    throw FormatException('计划文件不是合法 JSON: ${e.message}');
  }
  final root = _map(decoded, '根节点');
  _checkKeys(root, '根节点', const <String>[
    'name',
    'cell',
    'gap',
    'wallWidth',
    'doorWidth',
    'previewScale',
    'wallGrouping',
    'floors',
  ]);
  final floorsRaw = root['floors'];
  if (floorsRaw is! List || floorsRaw.isEmpty) {
    throw const FormatException('floors 必须是非空数组');
  }
  final wallGrouping = _enumValue<WallGrouping>(
    root['wallGrouping'] ?? 'floor',
    '根节点.wallGrouping',
    const <String, WallGrouping>{
      'floor': WallGrouping.floor,
      'region': WallGrouping.region,
    },
    '墙体分组方式',
  );
  final floors = <Floor>[];
  for (var i = 0; i < floorsRaw.length; i++) {
    final path = 'floors[$i]';
    final floor = _floor(_map(floorsRaw[i], path), path);
    if (wallGrouping == WallGrouping.region) {
      _requireGroups(floor, path);
    }
    floors.add(floor);
  }
  return MapPlan(
    name: _requiredStr(root, 'name', '根节点'),
    cell: _optNum(root, 'cell', 300, '根节点'),
    gap: _optNum(root, 'gap', 1, '根节点'),
    wallWidth: _optNum(root, 'wallWidth', 20, '根节点'),
    doorWidth: _optNum(root, 'doorWidth', 10, '根节点'),
    previewScale: _optNum(root, 'previewScale', 0.5, '根节点'),
    wallGrouping: wallGrouping,
    floors: floors,
  );
}

/// region 模式下没有楼层结构组兜底，自由墙段与遮挡块必须指明归属图层。
void _requireGroups(Floor floor, String path) {
  for (var i = 0; i < floor.walls.length; i++) {
    final group = floor.walls[i].group;
    if (group == null || group.isEmpty) {
      throw FormatException(
          '$path.walls[$i].group 在 wallGrouping=region 时必须显式指定');
    }
  }
  for (var i = 0; i < floor.masks.length; i++) {
    final group = floor.masks[i].group;
    if (group == null || group.isEmpty) {
      throw FormatException(
          '$path.masks[$i].group 在 wallGrouping=region 时必须显式指定');
    }
  }
}

Floor _floor(Map<String, dynamic> obj, String path) {
  _checkKeys(obj, path, const <String>[
    'name',
    'layer',
    'width',
    'height',
    'regions',
    'paths',
    'walls',
    'fixtures',
    'stairs',
    'masks',
  ]);
  return Floor(
    name: _requiredStr(obj, 'name', path),
    layer: _optStr(obj, 'layer', path),
    width: _requiredNum(obj, 'width', path),
    height: _requiredNum(obj, 'height', path),
    regions: _list<Region>(obj['regions'], '$path.regions', _region),
    paths: _list<Path>(obj['paths'], '$path.paths', _path),
    walls: _list<Wall>(obj['walls'], '$path.walls', _wall),
    fixtures: _list<Fixture>(obj['fixtures'], '$path.fixtures', _fixture),
    stairs: _list<Stairs>(obj['stairs'], '$path.stairs', _stairs),
    masks: _list<Mask>(obj['masks'], '$path.masks', _mask),
  );
}

Region _region(Map<String, dynamic> obj, String path) {
  final type = obj['type'] == null
      ? (obj.containsKey('polygon') ? 'polygon' : 'rect')
      : _enumValue<String>(
          obj['type'],
          '$path.type',
          const <String, String>{'rect': 'rect', 'polygon': 'polygon'},
          '矩形区域用 rect，多边形区域用 polygon',
        );
  final id = _requiredStr(obj, 'id', path);
  final name = _optStr(obj, 'name', path);
  final doors = _list<Door>(
    obj['doors'],
    '$path.doors',
    (door, doorPath) => _door(door, doorPath, id),
  );
  final group = _optStr(obj, 'group', path);
  final layer = _optStr(obj, 'layer', path);
  final showLabel = _optBool(obj, 'showLabel', true, path);
  final showId = _optBool(obj, 'showId', true, path);
  if (type == 'polygon') {
    _checkKeys(obj, path, const <String>[
      'type',
      'id',
      'name',
      'polygon',
      'doors',
      'group',
      'layer',
      'showLabel',
      'showId',
    ]);
    final polygon = _points(obj['polygon'], '$path.polygon');
    if (polygon.length < 3) {
      throw FormatException('$path.polygon 至少需要 3 个点');
    }
    return Region.polygon(
      id: id,
      name: name,
      polygon: polygon,
      doors: doors,
      group: group,
      layer: layer,
      showLabel: showLabel,
      showId: showId,
    );
  }
  _checkKeys(obj, path, const <String>[
    'type',
    'id',
    'name',
    'x',
    'y',
    'w',
    'h',
    'doors',
    'group',
    'layer',
    'showLabel',
    'showId',
  ]);
  return Region.rect(
    id: id,
    name: name,
    x: _requiredNum(obj, 'x', path),
    y: _requiredNum(obj, 'y', path),
    w: _requiredNum(obj, 'w', path),
    h: _requiredNum(obj, 'h', path),
    doors: doors,
    group: group,
    layer: layer,
    showLabel: showLabel,
    showId: showId,
  );
}

Door _door(Map<String, dynamic> obj, String path, String regionId) {
  _checkKeys(obj, path, const <String>[
    'side',
    'at',
    'width',
    'hinge',
    'inward',
    'doubleLeaf',
    'open',
    'recess',
  ]);
  return Door(
    region: regionId,
    side: _enumValue<WallSide>(
      obj['side'],
      '$path.side',
      const <String, WallSide>{
        'north': WallSide.north,
        'east': WallSide.east,
        'south': WallSide.south,
        'west': WallSide.west,
      },
      '门的所在边',
    ),
    at: _optNum(obj, 'at', 0.5, path),
    width: _optNum(obj, 'width', 1.5, path),
    hinge: _enumValue<DoorHinge>(
      obj['hinge'] ?? 'near',
      '$path.hinge',
      const <String, DoorHinge>{
        'near': DoorHinge.near,
        'far': DoorHinge.far,
      },
      '合页位置',
    ),
    inward: _optBool(obj, 'inward', true, path),
    doubleLeaf: _optBool(obj, 'doubleLeaf', false, path),
    open: _optBool(obj, 'open', false, path),
    recess: _optNum(obj, 'recess', 0, path),
  );
}

Path _path(Map<String, dynamic> obj, String path) {
  _checkKeys(obj, path, const <String>['name', 'points', 'width', 'group']);
  return Path(
    name: _optStr(obj, 'name', path),
    points: _points(obj['points'], '$path.points'),
    width: _optNum(obj, 'width', 0.5, path),
    group: _optStr(obj, 'group', path),
  );
}

Wall _wall(Map<String, dynamic> obj, String path) {
  _checkKeys(obj, path, const <String>['a', 'b', 'group']);
  return Wall(
    _point(obj['a'], '$path.a'),
    _point(obj['b'], '$path.b'),
    group: _optStr(obj, 'group', path),
  );
}

Fixture _fixture(Map<String, dynamic> obj, String path) {
  if (obj['polygon'] != null) {
    _checkKeys(obj, path, const <String>['polygon', 'group']);
    final polygon = _points(obj['polygon'], '$path.polygon');
    if (polygon.length < 3) {
      throw FormatException('$path.polygon 至少需要 3 个点');
    }
    return Fixture.polygon(
      polygon: polygon,
      group: _optStr(obj, 'group', path),
    );
  }
  _checkKeys(obj, path, const <String>[
    'x',
    'y',
    'w',
    'h',
    'group',
    'round',
    'ellipse',
  ]);
  return Fixture(
    x: _requiredNum(obj, 'x', path),
    y: _requiredNum(obj, 'y', path),
    w: _requiredNum(obj, 'w', path),
    h: _requiredNum(obj, 'h', path),
    group: _optStr(obj, 'group', path),
    round: _optBool(obj, 'round', false, path),
    ellipse: _optBool(obj, 'ellipse', false, path),
  );
}

Stairs _stairs(Map<String, dynamic> obj, String path) {
  _checkKeys(obj, path, const <String>[
    'x',
    'y',
    'w',
    'h',
    'steps',
    'vertical',
    'group',
  ]);
  return Stairs(
    x: _requiredNum(obj, 'x', path),
    y: _requiredNum(obj, 'y', path),
    w: _requiredNum(obj, 'w', path),
    h: _requiredNum(obj, 'h', path),
    steps: _optInt(obj, 'steps', 8, path),
    vertical: _optBool(obj, 'vertical', true, path),
    group: _optStr(obj, 'group', path),
  );
}

Mask _mask(Map<String, dynamic> obj, String path) {
  _checkKeys(obj, path, const <String>[
    'x',
    'y',
    'w',
    'h',
    'color',
    'group',
  ]);
  return Mask(
    x: _requiredNum(obj, 'x', path),
    y: _requiredNum(obj, 'y', path),
    w: _requiredNum(obj, 'w', path),
    h: _requiredNum(obj, 'h', path),
    color: _optStr(obj, 'color', path) ?? '#ffffff',
    group: _optStr(obj, 'group', path),
  );
}

List<T> _list<T>(
  Object? value,
  String path,
  T Function(Map<String, dynamic> obj, String path) parse,
) {
  if (value == null) {
    return <T>[];
  }
  if (value is! List) {
    throw FormatException('$path 必须是数组');
  }
  final out = <T>[];
  for (var i = 0; i < value.length; i++) {
    final itemPath = '$path[$i]';
    out.add(parse(_map(value[i], itemPath), itemPath));
  }
  return out;
}

Map<String, dynamic> _map(Object? value, String path) {
  if (value is Map<String, dynamic>) {
    return value;
  }
  throw FormatException('$path 必须是对象');
}

void _checkKeys(Map<String, dynamic> obj, String path, List<String> allowed) {
  for (final key in obj.keys) {
    if (!allowed.contains(key)) {
      throw FormatException(
          '$path 存在未知字段 "$key"，可用字段: ${allowed.join(', ')}');
    }
  }
}

String _requiredStr(Map<String, dynamic> obj, String key, String path) {
  final value = obj[key];
  if (value is String && value.isNotEmpty) {
    return value;
  }
  throw FormatException('$path.$key 必须是非空字符串');
}

String? _optStr(Map<String, dynamic> obj, String key, String path) {
  final value = obj[key];
  if (value == null) {
    return null;
  }
  if (value is String) {
    return value;
  }
  throw FormatException('$path.$key 必须是字符串');
}

double _num(Object? value, String path) {
  if (value is num) {
    return value.toDouble();
  }
  throw FormatException('$path 必须是数字');
}

double _requiredNum(Map<String, dynamic> obj, String key, String path) =>
    _num(obj[key], '$path.$key');

double _optNum(
  Map<String, dynamic> obj,
  String key,
  double fallback,
  String path,
) {
  if (!obj.containsKey(key) || obj[key] == null) {
    return fallback;
  }
  return _num(obj[key], '$path.$key');
}

int _optInt(Map<String, dynamic> obj, String key, int fallback, String path) {
  if (!obj.containsKey(key) || obj[key] == null) {
    return fallback;
  }
  final value = obj[key];
  if (value is int) {
    return value;
  }
  if (value is double && value == value.roundToDouble()) {
    return value.toInt();
  }
  throw FormatException('$path.$key 必须是整数');
}

bool _optBool(
  Map<String, dynamic> obj,
  String key,
  bool fallback,
  String path,
) {
  if (!obj.containsKey(key) || obj[key] == null) {
    return fallback;
  }
  final value = obj[key];
  if (value is bool) {
    return value;
  }
  throw FormatException('$path.$key 必须是布尔值');
}

Pt _point(Object? value, String path) {
  if (value is List && value.length == 2) {
    return Pt(_num(value[0], '$path[0]'), _num(value[1], '$path[1]'));
  }
  throw FormatException('$path 必须是 [x, y]');
}

List<Pt> _points(Object? value, String path) {
  if (value is! List) {
    throw FormatException('$path 必须是 [[x, y], ...] 点数组');
  }
  final out = <Pt>[];
  for (var i = 0; i < value.length; i++) {
    out.add(_point(value[i], '$path[$i]'));
  }
  return out;
}

T _enumValue<T>(
  Object? value,
  String path,
  Map<String, T> options,
  String label,
) {
  if (value is String) {
    final found = options[value];
    if (found != null) {
      return found;
    }
  }
  throw FormatException(
      '$path 必须是 ${options.keys.join('、')} 之一（$label）');
}
