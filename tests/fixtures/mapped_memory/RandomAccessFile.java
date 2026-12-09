package java.io;

public class RandomAccessFile {
    private final FileDescriptor fd = new FileDescriptor();
    private native void open0(String path, int mode) throws FileNotFoundException;
    public native long getFilePointer() throws IOException;

    public RandomAccessFile(String path, int mode) throws IOException {
        open0(path, mode);
    }

    public FileDescriptor getFD() {
        return fd;
    }
}
