/// 地图描述模型，长度单位统一为「格」。
library trpg_map_gen.model;

class Pt {
  final double x;
  final double y;

  const Pt(this.x, this.y);
}

enum WallSide { north, east, south, west }

enum DoorHinge { near, far }

/// 墙体分组方式：floor 归每层「结构」组，region 归各房间图层组。
enum WallGrouping { floor, region }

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

  /// 只留通道口、不画门扇与开启弧。
  final bool open;

  /// 门洞向房间内侧凹进的深度（格），0 表示贴墙不内凹。
  final double recess;

  const Door({
    required this.region,
    required this.side,
    this.at = 0.5,
    this.width = 1.5,
    this.hinge = DoorHinge.near,
    this.inward = true,
    this.doubleLeaf = false,
    this.open = false,
    this.recess = 0,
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

  /// 图层面板显示名，缺省取 name；同层重名会自动编号。
  final String? layer;

  /// 是否在画布上标出编号与名称，L 形房间的拼接段可关掉。
  final bool showLabel;

  /// 是否标出区域编号，普通场景可只留名称。
  final bool showId;

  const Region.rect({
    required this.id,
    this.name,
    required this.x,
    required this.y,
    required this.w,
    required this.h,
    this.doors = const <Door>[],
    this.group,
    this.layer,
    this.showLabel = true,
    this.showId = true,
  }) : polygon = null;

  const Region.polygon({
    required this.id,
    this.name,
    required List<Pt> this.polygon,
    this.doors = const <Door>[],
    this.group,
    this.layer,
    this.showLabel = true,
    this.showId = true,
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

/// 固定陈设：座位排、长椅、吧台、祭坛、医疗舱等大件。
class Fixture {
  final double x;
  final double y;
  final double w;
  final double h;

  /// 所属区域组或自定义图层名，缺省归入「陈设」组。
  final String? group;

  /// 圆角矩形（Excalidraw roundness），用于车辆、岛头等。
  final bool round;

  /// 正圆/椭圆，用于圆桌、圆凳、椅子等。
  final bool ellipse;

  /// 多边形轮廓点（格坐标），用于 L 形办公桌等非矩形陈设。
  final List<Pt>? polygon;

  const Fixture({
    required this.x,
    required this.y,
    required this.w,
    required this.h,
    this.group,
    this.round = false,
    this.ellipse = false,
  }) : polygon = null;

  const Fixture.polygon({
    required List<Pt> this.polygon,
    this.group,
  })  : x = 0,
        y = 0,
        w = 0,
        h = 0,
        round = false,
        ellipse = false;
}

/// 楼梯：外框加踏步横线，出入口留空。
class Stairs {
  final double x;
  final double y;
  final double w;
  final double h;
  final int steps;

  /// true 为踏步横线（上下行），false 为踏步竖线（左右行）。
  final bool vertical;

  /// 所属区域组或自定义图层名，缺省归入「楼梯」组。
  final String? group;

  const Stairs({
    required this.x,
    required this.y,
    required this.w,
    required this.h,
    this.steps = 8,
    this.vertical = true,
    this.group,
  });
}

/// 遮挡块：用背景色矩形盖住底图线条，用于暗门等需要显隐切换的掩护。
class Mask {
  final double x;
  final double y;
  final double w;
  final double h;
  final String color;
  final String? group;

  const Mask({
    required this.x,
    required this.y,
    required this.w,
    required this.h,
    this.color = '#ffffff',
    this.group,
  });
}

class Floor {
  final String name;

  /// 图层面板显示名，缺省与 name 相同；例如 name 用场景名、layer 用简短层名。
  final String? layer;

  /// 画布宽高（格），宽度决定楼层间距。
  final double width;
  final double height;
  final List<Region> regions;
  final List<Path> paths;
  final List<Wall> walls;
  final List<Fixture> fixtures;
  final List<Stairs> stairs;
  final List<Mask> masks;

  const Floor({
    required this.name,
    this.layer,
    required this.width,
    required this.height,
    this.regions = const <Region>[],
    this.paths = const <Path>[],
    this.walls = const <Wall>[],
    this.fixtures = const <Fixture>[],
    this.stairs = const <Stairs>[],
    this.masks = const <Mask>[],
  });

  String get layerName => layer ?? name;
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

  /// 墙体分组方式，缺省 floor 保持每层一个「结构」组。
  final WallGrouping wallGrouping;
  final List<Floor> floors;

  const MapPlan({
    required this.name,
    this.cell = 300,
    this.gap = 1,
    this.wallWidth = 20,
    this.doorWidth = 10,
    this.previewScale = 0.5,
    this.wallGrouping = WallGrouping.floor,
    this.floors = const <Floor>[],
  });
}
