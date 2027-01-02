# K30 状态面板

手机本机只读状态面板。工程目录：`/home/shingbd/projects/k30-status-panel`。

## 启动和停止

```sh
systemctl --user start k30-seatd.service k30-status-panel.service
systemctl --user stop k30-status-panel.service
```

手动启动：

```sh
/home/shingbd/projects/k30-status-panel/session/start-panel.sh
/home/shingbd/projects/k30-status-panel/session/stop-panel.sh
```

停止只结束这块屏幕上的面板会话，不碰无界面 Sway、SSH 和 USB 串口。

## 背光

背光写入需要 root。若屏幕仍是黑的：

```sh
sudo lmi-power backlight brightness 900
```

## 熄屏和唤醒

没有触摸约 30 秒后，面板会关掉 DSI 输出。再点一下屏幕会重新打开面板。电源键仍由现有的 `lmi-power-keysd` 切换背光。

背光本身仍要 root 才能点亮。屏幕输出可以在用户会话里开关，但亮度是 0 时看起来仍是黑的。

## 页面

概览、电源、网络、服务、存储。底部标签可点，左右滑动时页面跟着手指移动。右下角可在夜航和晴昼之间切换。状态大约每两秒采集一次，画面只在内容变化时重画。
