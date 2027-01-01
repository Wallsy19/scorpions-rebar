# Scorpion's Rebar：让 NVIDIA、AMD 和 Intel Arc 显卡用上 Resizable BAR

[English](../README.md) · **简体中文** · [Español](README.es.md) · [Português (Brasil)](README.pt-BR.md) · [Русский](README.ru.md) · [Türkçe](README.tr.md) · [Français](README.fr.md) · [日本語](README.ja.md) · [Magyar](README.hu.md)

> 这是简短版本。[英文页面](../README.md)内容最全，也总是最新的。从 1.8.0 版起，安装程序和 Games 程序会使用 Windows 的语言；您也可以在右上角的列表中选择其他语言。U 盘自身的启动画面是英文的。

**您会说中文吗？欢迎帮忙！** 一位用户已经检查并改正过本页（[issue #4](https://github.com/Wallsy19/scorpions-rebar/issues/4)），但仍可能有错误。如果您愿意，请[帮我们改正](https://github.com/Wallsy19/scorpions-rebar/issues/new?template=translation.yml)：把有问题的句子和更好的说法发给我们就行，不需要会编程。

只需一个 U 盘，就能在 BIOS 做不到的情况下，为 **NVIDIA** 和 **AMD** 显卡打开 Resizable BAR，**不需要刷写任何东西**：不修改 BIOS，也不改动显卡。U 盘上的小程序会先打开显存大窗口，然后启动 Windows 或 Linux。

- **对所有游戏和程序有效**，直到您重启电脑。每次开机都要从 U 盘启动。
- **容易还原。** 不插 U 盘重启，大窗口就没有了。只有您改过的显卡驱动设置会保留，直到您把它们改回去。
- **Secure Boot（安全启动）关闭或开启都可以。**
- **免费。**

**[下载最新版本](https://github.com/Wallsy19/scorpions-rebar/releases/latest)**

> [!NOTE]
> 本程序不刷写任何东西，所以不会因为刷写失败而损坏主板。我自己的电脑也在用它，到目前为止也没有人报告过损坏。如果启动出了问题，请长按电源键关机，拔掉 U 盘，然后正常开机。如果屏幕仍然全黑，连 BIOS 画面都没有，请拔掉电源线 30 秒。请先保存好您的工作；如果您使用 BitLocker，请准备好恢复密钥。请阅读[开始之前](#开始之前)。

## 我的显卡能用吗？

| 状态 | 显卡 |
|---|---|
| ✅ 可用（我们测试过或用户报告过） | GTX 1650、GTX 1660 Super、GTX 1660 Ti、RTX 2060 6 GB、RTX 2060 12 GB、RTX 2060 Super、RTX 2070、RTX 2070 Super、RTX 2080 Super、RTX 2080 Ti、RTX 3060 12 GB、RTX 5060 Ti 16 GB、GTX 1050 Ti、GTX 1060 6 GB、GTX 1070、GTX 1080、GTX 1080 Ti、Titan Xp、AMD RX 6750 GRE 12 GB、AMD RX 7600、AMD RX 6600、AMD RX 6600M、AMD RX 5500 XT、AMD RX 580、AMD RX 560 4 GB、AMD RX 470、AMD RX Vega 56 |
| 🟡 尚未测试，请告诉我们结果 | 其他 RTX 20 和 GTX 16；主板 BIOS 没有 Resizable BAR 选项时的 RTX 30、40、50 以及 AMD RX 400 至 RX 9000、RX Vega、Radeon VII；其他 GTX 10 和 Titan V（仅限 1.9.3 及更高版本） |
| ❌ 不可用 | GTX 900 及更早；AMD R9、R7 及更早；处理器自带的核显；没有 UEFI 的主板 |

显卡还没有测试过？第一次请先按 **R**：它只生成报告，不改变任何东西。请把报告[发给我们](https://github.com/Wallsy19/scorpions-rebar/issues/new/choose)。

如果您用的是 RTX 30 或更新、或者 AMD 显卡，而 BIOS 里有 Resizable BAR 选项，请直接使用该选项，不需要这个 U 盘。

## 开始之前

- 在 BIOS 设置中**开启 Above 4G Decoding**。没有这个设置？在台式机上现在不一定需要它：在 Windows 上，1.9.3 版没有它也可能可以使用。
- 电脑需要能通过 UEFI 启动。如果 Windows 是用旧方式安装的（`msinfo32` 中的 BIOS 模式不是 *UEFI*），在大多数主板上也可以用：安装程序会补上所需的启动文件。
- **BitLocker 或设备加密：** 请先准备好**恢复密钥**，Windows 可能会要求输入。
- ⚠️ **如果在安装程序中选择 U 盘，U 盘上的所有内容都会被删除。**

## 使用方法

1. 从 [Releases](https://github.com/Wallsy19/scorpions-rebar/releases/latest) 下载 `Scorpions-Rebar-<version>-Setup.exe` 并打开（适用于 Windows 10 和 11）。安装程序没有付费证书，所以 Windows 可能显示类似“Windows 已保护你的电脑”的提示：点击“更多信息”，再点击“仍要运行”。
2. 选择您的 U 盘，点击 **制作**。安装程序会自动选择适合 Secure Boot 状态的版本，并告诉您下一步怎么做。如果是 RX 400、RX 500、RX Vega 或 Radeon VII，它还会询问是否开启 AMD 驱动所需的设置：请点击“是”。
3. 重启电脑，打开启动菜单（技嘉按 F12，华硕按 F8，微星和华擎按 F11），选择 U 盘的 `UEFI:` 项。
4. 按下其中一个键：

   | 按键 | 作用 |
   |---|---|
   | **Enter**（或等待 10 秒） | 打开大窗口并启动系统 |
   | **N** | 像平时一样启动 |
   | **R** | 只生成一份报告，不改变任何东西 |

   如果电脑上有多个系统（例如 Windows 和 Linux），它接着会询问启动哪一个：按下对应的数字键。不按键的话，15 秒后启动第一个。

5. 屏幕可能会黑一两分钟。如果 5 分钟后仍然没有画面：长按电源键关机，拔掉 U 盘，然后正常开机。
6. 进入 Windows 后，打开 U 盘上的 `Scorpions-Rebar-Games.exe`。NVIDIA 显卡：点击 **为我的所有游戏开启**，否则 NVIDIA 驱动不会在大多数游戏中使用大窗口。AMD 显卡：它会显示 AMD 驱动是否在使用大窗口。

**怎样确认已生效？** 在 *GPU-Z* 的 *Advanced* 页选择 *Resizable BAR*，看窗口大小。没有生效时是 256 MB。以大小为准：在 GTX 16 和 RTX 20 上，NVIDIA App 总是显示“否”，这是正常的。

## Secure Boot 开启时

只有第一次需要批准本项目的密钥。蓝色界面是英文的：

1. *Security Violation*：按 Enter。
2. *Press any key to perform MOK management*：在 10 秒内按任意键。
3. 选择 **Enroll key from disk**，然后选择 U 盘，再选择 `scorpions-rebar.cer`。
4. 选择 **View key 0** 检查密钥。*[Fingerprint]* 下面必须是：

   ```
   d6 a7 e5 2c 84 6c a2 80 67 7f
   ed 4c 03 9e 1a f9 ba b5 de 8d
   ```

   如果不一样，请停止：选择 **Continue**，再选择 **No**。如果一样：按 Enter，选择 **Continue**，再选择 **Yes**。
5. 选择 **Reboot**，然后再次从 U 盘启动。

## 效果如何？

不要期待奇迹：有些游戏会变快，有些没有变化，有些反而会变慢。Games 程序里的 **找出最佳设置** 会测量游戏在不同设置下的表现，并告诉您哪个最好。

U 盘上的程序不会读写任何游戏的文件或内存，也不安装驱动。

## 如果不成功

不插 U 盘重启即可。请[提交报告](https://github.com/Wallsy19/scorpions-rebar/issues/new/choose)，并附上 U 盘里的 `scorpions-rebar.txt`。您可以用中文写。成功了也请告诉我们！

更多说明请看英文页面：[AMD 显卡](../README.md#amd-cards)、[Secure Boot](../README.md#with-secure-boot-on)、[常见问题](../README.md#if-it-does-not-work)。

## 许可

本程序是开源软件，采用 [GNU GPL 第 3 版](../LICENSE.md)许可：您可以免费使用、分享、修改，也可以发布自己的版本，但必须使用相同的许可并提供源代码。每份副本和每个修改版都必须保留[署名](../CREDIT.md)，修改版还必须注明经过修改。*Scorpion's Rebar* 这个名称和蝎子标志仍属于本项目，修改版请另取名称。以英文文本为准。署名就是这一行：

```
Scorpion's Rebar by Wallsy: https://github.com/Wallsy19/scorpions-rebar
```

唯一的官方下载地址是本项目的 [Releases](https://github.com/Wallsy19/scorpions-rebar/releases) 页面。本项目并非由 NVIDIA 或 AMD 制作、支持或认可。
