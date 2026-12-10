import java.io.File;
import java.io.FileDescriptor;
import java.io.FileInputStream;
import java.io.FileNotFoundException;
import java.io.FileReader;
import java.io.IOException;
import java.lang.reflect.Constructor;
import java.lang.reflect.InvocationTargetException;
import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;

public class FileReaderProbe {
    private static void read(FileReader reader) throws IOException {
        char[] buffer = { 'x', 'x', 'x', 'x', 'x', 'x', 'x', 'x' };
        boolean ready = reader.ready();
        int count = reader.read(buffer, 1, buffer.length - 1);
        System.out.println(reader.getEncoding() + "|" + ready + "|" + count + "|"
                + new String(buffer, 1, count) + "|" + buffer[0] + "|" + reader.read());
        reader.close();
        reader.close();
        try {
            reader.read();
            System.out.println("closed reader returned");
        } catch (IOException expected) {
            System.out.println("closed|" + reader.getEncoding());
        }
    }

    private static String failure(Constructor<FileReader> constructor, Object path, Charset charset)
            throws ReflectiveOperationException {
        try (FileReader reader = constructor.newInstance(path, charset)) {
            return "opened";
        } catch (InvocationTargetException expected) {
            return expected.getCause().getClass().getSimpleName();
        } catch (IOException unexpected) {
            return unexpected.getClass().getSimpleName();
        }
    }

    public static void main(String[] args) throws Exception {
        File text = new File(args[0]);
        File latin = new File(args[1]);
        File missing = new File(args[2]);
        read(new FileReader(text.getPath()));
        read(new FileReader(text));
        try (FileInputStream stream = new FileInputStream(text)) {
            System.out.println("shared prefix|" + (char) stream.read());
            FileDescriptor descriptor = stream.getFD();
            read(new FileReader(descriptor));
            System.out.println("shared closed|" + !descriptor.valid());
        }
        try {
            new FileReader(missing).close();
        } catch (FileNotFoundException expected) {
            System.out.println("missing|" + expected.getClass().getSimpleName());
        }

        Constructor<FileReader> path = FileReader.class.getConstructor(String.class);
        Constructor<FileReader> descriptor = FileReader.class.getConstructor(FileDescriptor.class);
        System.out.println("declared|" + FileReader.class.getConstructors().length
                + "|" + path.getExceptionTypes()[0].getSimpleName()
                + "|" + descriptor.getExceptionTypes().length);
        try {
            Constructor<FileReader> asFile = FileReader.class.getConstructor(File.class, Charset.class);
            Constructor<FileReader> asName = FileReader.class.getConstructor(String.class, Charset.class);
            read(asFile.newInstance(latin, StandardCharsets.ISO_8859_1));
            read(asName.newInstance(latin.getPath(), StandardCharsets.ISO_8859_1));
            System.out.println("charset throws|" + asName.getExceptionTypes()[0].getSimpleName()
                    + "|" + failure(asFile, latin, null) + "|" + failure(asFile, missing, null));
        } catch (NoSuchMethodException olderRelease) {
            System.out.println("charset constructors unavailable");
        }
    }
}
