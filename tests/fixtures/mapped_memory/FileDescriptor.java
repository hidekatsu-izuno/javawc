package java.io;

public final class FileDescriptor {
    private int fd = -1;
    private long handle = -1;
    private boolean append;
    private native void close0() throws IOException;

    public int descriptor() {
        return fd;
    }

    public void close() throws IOException {
        close0();
    }
}
