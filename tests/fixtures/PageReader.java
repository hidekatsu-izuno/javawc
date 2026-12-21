package fixture;

import java.io.IOException;
import java.io.Reader;

public final class PageReader extends Reader {
    public final IOException failure = new IOException("read failed");
    public int reads;
    public boolean closed;

    @Override public int read(char[] dst, int offset, int size) throws IOException {
        if (reads++ > 0) throw failure;
        dst[offset] = '&';
        return 1;
    }

    @Override public void close() { closed = true; }
}
