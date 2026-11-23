# Input/output errors (`pikopiko::lang::io_error`, `Texts::io_error`). Keys are the same in every language.
# Common kinds get our own text so that OS messages (written in the OS language) do not mix in.

io-not-found = file not found
io-permission-denied = permission denied
io-already-exists = already exists
io-invalid-data = not valid UTF-8, or the data is broken
io-unexpected-eof = the data ended unexpectedly
io-broken-pipe = the other end was closed
io-out-of-memory = out of memory
io-unsupported = not supported on this system
io-other = input/output error ({ $detail })
