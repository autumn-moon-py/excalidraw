/// 地图描述模型，长度单位统一为「格」。
library trpg_map_gen.model;

class Pt {
  final double x;
  final double y;

  const Pt(this.x, this.y);
}

enum WallSide { north, east, south, west }

enum DoorHinge { near, far }

/// 挂在房间边上的一道门。
class Door {
  final String region;
  final WallSide side;

  /// 门洞中心沿该边的比例位置（0..1）。
  final double at;

  /// 门洞宽度（格）。
  final double width;
  final DoorHinge hinge;

  /// 是否朝房间内侧开启。
  final bool inward;
  final bool doubleLeaf;

  const Door({
    required this.region,
    required this.side,
    this.at = 0.5,
    this.width = 1.5,
    this.hinge = DoorHinge.near,
    this.inward = true,
    this.doubleLeaf = false,
  });
}

/// 区域：矩形房间或任意多边形地块。
class Region {
  final String id;
  final String? name;
  final double x;
  final double y;
  final double w;
  final double h;
  final List<Pt>? polygon;
  final List<Door> doors;
  final String? group;

  const Region.rect({
    required this.id,
    this.name,
    required this.x,
    required this.y,
    required this.w,
    required this.h,
    this.doors = const <Door>[],
    this.group,
  }) : polygon = null;

  const Region.polygon({
    required this.id,
    this.name,
    required List<Pt> this.polygon,
    this.doors = const <Door>[],
    this.group,
  })  : x = 0,
        y = 0,
        w = 0,
        h = 0;

  String get groupName => group ?? id;
}

class Path {
  final String? name;
  final List<Pt> points;

  /// 路宽（格）。
  final double width;
  final String? group;

  const Path({
    this.name,
    required this.points,
    this.width = 0.5,
    this.group,
  });
}

/// 不属于任何区域的自由墙段。
class Wall {
  final Pt a;
  final Pt b;
  final String? group;

  const Wall(this.a, this.b, {this.group});
}

class Floor {
  final String name;

  /// 画布宽高（格），宽度决定楼层间距。
  final double width;
  final double height;
  final List<Region> regions;
  final List<Path> paths;
  final List<Wall> walls;

  const Floor({
    required this.name,
    required this.width,
    required this.height,
    this.regions = const <Region>[],
    this.paths = const <Path>[],
    this.walls = const <Wall>[],
  });
}

class MapPlan {
  final String name;

  /// 每格像素。
  final double cell;

  /// 层间空隙（格）。
  final double gap;
  final double wallWidth;
  final double doorWidth;

  /// PNG 预览缩放比例。
  final double previewScale;
  final List<Floor> floors;

  const MapPlan({
    required this.name,
    this.cell = 300,
    this.gap = 1,
    this.wallWidth = 20,
    this.doorWidth = 10,
    this.previewScale = 0.5,
    this.floors = const <Floor>[],
  });
}
