# Stitch 产出记录（batch1）

- project: `projects/6013778475693913627`（relay PWA redesign batch1）
- design system dark: `assets/9299397405373771866`（relay dark green, DARK, #20744A）
- design system light: `assets/4651235188656197947`（relay light, LIGHT, #20744A）

## 屏1：会话列表

- screen: `projects/6013778475693913627/screens/f2d498e0e9344ddcb52b641f331c05ba`
- screenshot: `projects/6013778475693913627/files/f352d0fb4c9a4382a3b1b3c3591ebebe`
- download: 见工具返回 `outputComponents[0].design.screens[0].screenshot.downloadUrl`
- 要素：顶栏品牌+在线态、搜索、Today/Yesterday/Earlier 分组+计数+折叠、状态点（绿/amber/灰）、标题单行省略+工具徽标+相对时间、右 chevron、底部 sticky 新建按钮。

## 屏2：聊天区

- screen: `projects/6013778475693913627/screens/5d8ee5af9b02471db0fcbcb09ac81f1c`
- 要素：回退+标题+分支徽标+Agent Live、thinking 折叠行、工具卡（执行耗时+stdout 展开）、assistant diff 代码块+复制、用户右气泡、执行中状态+快捷 pill、底部 composer（附件+`/`+输入框+圆形发送）。

## 屏3：输入框聚焦（slash 弹窗）

- screen: `projects/6013778475693913627/screens/5f2dbf1fb7ee45b0bd6b8d463fec4026`
- 要素：背景虚化、`/commit`（高亮）/`/test`/`/explain`/`/clear` 命令列表（等宽徽标+描述+快捷键）、`@auth.ts` 上下文 chip、focus ring、stale 横幅变体位。
