package java.io;

public class FileOutputStream {
    private final FileDescriptor fd = new FileDescriptor();
    private native void open0(String path, boolean append) throws FileNotFoundException;

    public FileOutputStream(String path, boolean append) throws IOException {
        open0(path, append);
    }

    public FileDescriptor getFD() { return fd; }
}
