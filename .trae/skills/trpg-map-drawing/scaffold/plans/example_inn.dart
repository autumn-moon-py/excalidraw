import 'package:trpg_map_gen/trpg_map_gen.dart';

void main() {
  final plan = MapPlan(
    name: '示例旅店',
    floors: <Floor>[
      Floor(
        name: '1F',
        width: 14,
        height: 16,
        regions: <Region>[
          Region.rect(id: '走廊', x: 2, y: 8, w: 10, h: 2, doors: <Door>[
            Door(
              region: '走廊',
              side: WallSide.east,
              at: 0.5,
              width: 2,
              doubleLeaf: true,
            ),
          ]),
          Region.rect(
            id: '101',
            name: '客房',
            x: 2,
            y: 3,
            w: 5,
            h: 5,
            doors: <Door>[
              Door(region: '101', side: WallSide.south, at: 0.6),
            ],
          ),
          Region.rect(
            id: '102',
            name: '客房',
            x: 7,
            y: 3,
            w: 5,
            h: 5,
            doors: <Door>[
              Door(region: '102', side: WallSide.south, at: 0.4),
            ],
          ),
          Region.rect(
            id: '103',
            name: '客房',
            x: 2,
            y: 10,
            w: 5,
            h: 5,
            doors: <Door>[
              Door(region: '103', side: WallSide.north, at: 0.5),
            ],
          ),
          Region.rect(
            id: '104',
            name: '客房',
            x: 7,
            y: 10,
            w: 5,
            h: 5,
            doors: <Door>[
              Door(region: '104', side: WallSide.north, at: 0.5),
            ],
          ),
        ],
      ),
      Floor(
        name: '2F',
        width: 14,
        height: 16,
        regions: <Region>[
          Region.rect(id: '走廊', x: 2, y: 8, w: 10, h: 2),
          Region.rect(
            id: '201',
            name: '客房',
            x: 2,
            y: 3,
            w: 5,
            h: 5,
            doors: <Door>[
              Door(region: '201', side: WallSide.south, at: 0.5),
            ],
          ),
          Region.rect(
            id: '202',
            name: '客房',
            x: 7,
            y: 3,
            w: 5,
            h: 5,
            doors: <Door>[
              Door(
                region: '202',
                side: WallSide.south,
                at: 0.5,
                doubleLeaf: true,
              ),
            ],
          ),
          Region.rect(
            id: '203',
            name: '客房',
            x: 2,
            y: 10,
            w: 5,
            h: 5,
            doors: <Door>[
              Door(region: '203', side: WallSide.north, at: 0.5),
            ],
          ),
        ],
      ),
    ],
  );

  final base = exportPlan(plan, 'out/example_inn');
  print('已生成 $base.json 与 $base.png');
  print('下一步: wb build $base.json -o $base.excalidraw');
}
