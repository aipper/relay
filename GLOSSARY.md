# Relay

Relay 是一个运行编码代理、并把执行过程暴露给远程客户端的工作台上下文。

## Language

### 工作归属

**Project**:
一个主机上的显式工作归属单元，对应一个根目录；运行时绝不从目录路径推断归属。
_Avoid_: workspace（当指归属记录时）, repo

**Host**:
运行代理进程并拥有本地文件与工具环境的一台机器。
_Avoid_: server, environment（当指机器时）

### 会话与执行

**Thread**:
一个 **Project** 下的持久对话与工作历史，由一个或多个 **Run** 组成并跨 provider 进程退出仍然存在；同一时刻至多有一个活动 **Run**，UI 中的“会话”指 Thread。
_Avoid_: session, agent session, chat, conversation

**Run**:
属于一个 **Thread** 的一次 provider 运行时执行实例，拥有按执行顺序排列的事件流，可在退出前接收多次输入。
_Avoid_: turn, job, task, session

**Provider Session**:
由外部编码代理拥有并持久化的原生会话，作为 **Thread** 恢复 provider 状态时引用的句柄。
_Avoid_: session（裸用）, agent

**App Session**:
一个已登录的浏览器或设备会话，仅表达认证状态，与 **Thread** 和 **Provider Session** 无关。
_Avoid_: session（裸用）, login token

**Fork**:
从源 **Thread** 的某个边界在同一 **Project** 下创建新 **Thread**，以新的 **Provider Session** 和 **Run** 开始，只带入有界只读上下文交接；源 Thread 与源 Provider Session 不受影响。
_Avoid_: branch, clone

**Handoff Snapshot**:
从源 **Thread** 某一边界构造的有界只读历史文件，保存在目标 **Host** 的 relay 状态目录中，供 Fork 的新 **Run** 通过路径引用。
_Avoid_: transcript copy, context dump
