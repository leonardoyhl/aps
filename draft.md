aps —— Agent Provider Switch

```shell
# 添加Codex供应商：终端依次输入名称、ID、Base URL、API Key，支持上下移动光标
# 当名称仅包含字母+连字符/下划线时，ID可不输入，与名称一致；当名称仅包含字母+空格时，ID可不输入，空格转为连字符；当名称包含汉字时，需要用户自行输入ID，仅支持字母+连字符/下划线。统一转为全小写
# 可简化为：aps codex add
aps codex provider add
# 列出Codex供应商：ID、名称、Base URL、API Key
# 可简化为：aps codex list
aps codex provider list
# 使用Codex供应商
# 当传provider-id时，直接使用对应供应商；当没有传provider-id时，在终端上下移动选择供应商
# 可简化为：aps codex use
aps codex provider use <provider-id>
# 恢复Codex会话
# 当传session-id时，直接恢复对应会话；当没有传session-id时，在终端上下移动选择会话，支持类似Codex的终端筛选——工作目录Cwd/All、状态Active/Archived、排序Updated/Created
# 当目标session的provider与当前provider一致时，直接执行codex resume <session-id>；当不一致时，执行codex fork <session-id>，达到恢复会话的同时，切换供应商，以规避Codex对供应商一致性的校验
# 可简化为：aps codex resume
aps codex session resume <session-id>

# 添加Codex别名/分身：终端依次输入别名名称（仅字母+数字+连字符，如codex2）、Home目录
# 确认后创建Home目录、将命令别名添加到环境配置文件中（如 alias codex2='CODEX_HOME="$HOME/.codex2" codex' 写入MacOS .zshrc或Linux .bashrc）
aps codex alias add
# 列出Codex别名/分身：别名名称、Home目录
aps codex alias list
# 启动Codex分身，并支持provider-use、session-resume命令
aps codex2
```
