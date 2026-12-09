package sun.nio.ch;

import java.io.FileDescriptor;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.RandomAccessFile;

public class FileCopyProbe {
    private static final String SOURCE = "/data/source";
    private static final String TARGET = "/data/target";
    private static final long UNSUPPORTED_CASE = -6;

    public static void exercise() throws IOException {
        RandomAccessFile source = new RandomAccessFile(SOURCE, 1);
        RandomAccessFile target = new RandomAccessFile(TARGET, 2);
        FileDescriptor input = source.getFD();
        FileDescriptor output = target.getFD();
        try {
            long[] inputKey = FileKey.words(input);
            long[] outputKey = FileKey.words(output);
            check(inputKey[0] != outputKey[0] || inputKey[1] != outputKey[1],
                    "distinct file identities");
            UnixFileDispatcherImpl.seek0(input, 2);
            UnixFileDispatcherImpl.seek0(output, 1);
            check(FileDispatcherImpl.transferTo0(input, 4, 3, output, false) == 3
                    && source.getFilePointer() == 2 && target.getFilePointer() == 4,
                    "transferTo positions");

            UnixFileDispatcherImpl.seek0(input, 8);
            check(FileDispatcherImpl.transferFrom0(input, output, 6, 4, false) == 4
                    && source.getFilePointer() == 12 && target.getFilePointer() == 4,
                    "transferFrom positions");
            check(FileDispatcherImpl.transferFrom0(input, output, 10, Long.MAX_VALUE, false) == 4
                    && source.getFilePointer() == 16 && target.getFilePointer() == 4,
                    "partial copy at EOF");
            check(FileDispatcherImpl.transferTo0(input, 16, 4, output, false) == 0
                    && target.getFilePointer() == 4, "transfer at EOF");
            check(FileDispatcherImpl.transferFrom0(input, output, 0, 0, false) == 0
                    && source.getFilePointer() == 16, "zero-length transfer");

            RandomAccessFile alias = new RandomAccessFile("/data/alias", 2);
            try {
                long[] aliasKey = FileKey.words(alias.getFD());
                check(aliasKey[0] == inputKey[0] && aliasKey[1] == inputKey[1],
                        "hard link identity");
                UnixFileDispatcherImpl.seek0(alias.getFD(), 3);
                check(FileDispatcherImpl.transferTo0(input, 2, 4, alias.getFD(), false)
                        == UNSUPPORTED_CASE && alias.getFilePointer() == 3
                        && source.getFilePointer() == 16, "overlap across two opens");
                check(FileDispatcherImpl.transferTo0(input, 12, 2, alias.getFD(), false) == 2
                        && alias.getFilePointer() == 5 && source.getFilePointer() == 16,
                        "disjoint transfer within a file");
            } finally {
                alias.getFD().close();
            }

            FileDescriptor appended = new FileOutputStream(TARGET, true).getFD();
            try {
                check(FileDispatcherImpl.transferTo0(input, 0, 1, appended, true) == UNSUPPORTED_CASE
                        && FileDispatcherImpl.transferFrom0(input, appended, 0, 1, true)
                        == UNSUPPORTED_CASE, "append fallback");
            } finally {
                appended.close();
            }

            boolean direct = false;
            try {
                direct = UnixFileDispatcherImpl.setDirect0(input) > 0;
            } catch (IOException unavailable) {
                // Direct I/O is optional on the host filesystem.
            }
            if (direct) {
                check(FileDispatcherImpl.transferTo0(input, 0, 1, output, false) == UNSUPPORTED_CASE
                        && target.getFilePointer() == 4, "direct I/O fallback");
            }
        } finally {
            input.close();
            output.close();
        }
    }

    private static void check(boolean condition, String stage) throws IOException {
        if (!condition) {
            System.err.println(stage);
            throw new IOException(stage);
        }
    }
}

final class FileKey {
    private static native void init(FileDescriptor fd, long[] words) throws IOException;

    static long[] words(FileDescriptor fd) throws IOException {
        long[] key = new long[2];
        init(fd, key);
        return key;
    }
}

class UnixFileDispatcherImpl {
    static native long seek0(FileDescriptor fd, long offset) throws IOException;
    static native int setDirect0(FileDescriptor fd) throws IOException;
}

final class FileDispatcherImpl extends UnixFileDispatcherImpl {
    private static native void init0();
    static { init0(); }

    static native long transferTo0(FileDescriptor source, long position, long count,
                                   FileDescriptor target, boolean append);
    static native long transferFrom0(FileDescriptor source, FileDescriptor target,
                                     long position, long count, boolean append);
}
