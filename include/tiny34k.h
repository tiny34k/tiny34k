// Tiny34K C 接口。iOS 把 Tiny34K.xcframework 拖进工程，
// 本头文件加进 bridging header，Swift 里直接调。
#ifndef TINY34K_H
#define TINY34K_H

#ifdef __cplusplus
extern "C" {
#endif

// 空话检查分数 0-100。text 为 UTF-8 C 字符串。
double tiny34k_firstline_score(const char *text);

// 查AI味分数 0-100，越高套话越重。
double tiny34k_deai_score(const char *text);

// 空话检查 JSON：{"score":89.0,"band":"刚好"}。用完调 tiny34k_free_string。
char *tiny34k_firstline_json(const char *text);

// 查AI味 JSON：分数、档位、命中词组及改法。用完调 tiny34k_free_string。
char *tiny34k_deai_json(const char *text);

// 给 WASM/FFI 调用方分配缓冲区写输入字符串，len 为字节数。
unsigned char *tiny34k_alloc(unsigned long len);
void tiny34k_dealloc(unsigned char *ptr, unsigned long len);

// 释放上面两个 JSON 函数返回的字符串。
void tiny34k_free_string(char *ptr);

#ifdef __cplusplus
}
#endif

#endif
