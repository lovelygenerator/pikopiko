# 入出力のエラー（`pikopiko::lang::io_error`・`Texts::io_error`）。キーは io-en.ftl と同じにする（ビルドが確かめる）。
# よくある種類は自前の文にして、OS の文（OS の言語で書かれる）を混ぜない。

io-not-found = ファイルが見つからない
io-permission-denied = アクセスが許されていない
io-already-exists = すでにある
io-invalid-data = UTF-8 でない、またはデータが壊れている
io-unexpected-eof = データが途中で終わっている
io-broken-pipe = 相手が閉じた
io-out-of-memory = メモリが足りない
io-unsupported = このシステムでは使えない
io-other = 入出力のエラー（{ $detail }）
