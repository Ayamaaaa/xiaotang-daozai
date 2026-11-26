# 字体文件

这个目录在仓库里**只有说明和许可声明**，字体文件本身不入库。

## 为什么

界面用到两套 Apple 专有字体：

| 用途 | 字体 | 使用者 |
|---|---|---|
| 拉丁字母、数字 | SF Pro Text / Display | `scripts/subset-sf-pro.py` |
| 中文 | 苹方 PingFang SC | `scripts/subset-pingfang.py` |

两者都受 Apple 字体许可限制，不能随本 MIT 项目分发，所以仓库不含字体二进制。
`src/theme.rs` 通过 `include_bytes!` 引用它们，**缺少文件时编译会直接报错**。

## 构建前要做什么

1. 准备字体源文件，放到项目根目录（文件名需匹配脚本里的 glob）：
   - `SF Pro Fonts/`：`SF-Pro-Text-{Regular,Semibold,Bold}.otf`、`SF-Pro-Display-{Regular,Semibold,Bold}.otf`
   - `苹方字体/`：`PingFang *{Regular,Medium,Bold}*.ttf`（没有这个目录时脚本会退回系统字体目录）
2. 生成子集（每档约 0.15 MB / 2.3 MB，只保留界面实际用到的字符）：

   ```bash
   python scripts/subset-sf-pro.py
   python scripts/subset-pingfang.py
   ```

3. 正常 `cargo build --release`。

## 不想要这些字体怎么办

去掉 `src/theme.rs` 里的 `SF_PRO_TEXT`、`SF_PRO_DISPLAY`、`PINGFANG` 三份 `include_bytes!`
和对应的 `embed_static` 调用，字体链会自动回退到系统字体（Segoe UI / 微软雅黑），
功能不受影响，只是观感变成系统默认。

许可细节见同目录 `LICENSE.txt`。
