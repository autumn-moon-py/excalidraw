/// 跑团地图生成脚手架：只描述区域与连接，其余交给 wb。
library trpg_map_gen;

export 'src/builder.dart' show SceneDoc, buildScene;
export 'src/export.dart' show exportPlan;
export 'src/model.dart';
export 'src/plan_json.dart' show loadPlanFile, parsePlan;
