import java.io.IOException;
import java.lang.reflect.Method;
import java.nio.file.FileAlreadyExistsException;
import java.nio.file.Files;
import java.nio.file.NoSuchFileException;
import java.nio.file.OpenOption;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.nio.file.StandardOpenOption;
import java.util.Arrays;

public class FilesWriteBytesProbe {
    public static void main(String[] args) throws Exception {
        Path output = Paths.get("contents.bin");
        byte[] large = new byte[20031];
        for (int i = 0; i < large.length; i++) large[i] = (byte) (31 * i);
        System.out.println("large=" + (output == Files.write(output, large)) + "/"
                + Arrays.equals(large, Files.readAllBytes(output)));

        Files.write(output, new byte[] { 1, 2, 3 });
        Files.write(output, new byte[] { 4, 5 }, StandardOpenOption.APPEND);
        Files.write(output, new byte[] { 6 }, StandardOpenOption.WRITE);
        System.out.println("updates=" + Arrays.toString(Files.readAllBytes(output)));

        try {
            Files.write(output, (byte[]) null);
            throw new AssertionError("accepted null data");
        } catch (NullPointerException expected) {
            System.out.println("null-preserves=" + Files.size(output));
        }
        try {
            Files.write(output, new byte[] { 0 }, StandardOpenOption.CREATE_NEW);
            throw new AssertionError("overwrote existing file");
        } catch (FileAlreadyExistsException expected) {
            System.out.println(expected.getClass().getSimpleName() + "/" + expected.getFile());
        }
        try {
            Files.write(Paths.get("absent.bin"), new byte[] { 0 }, StandardOpenOption.WRITE);
            throw new AssertionError("created file with WRITE only");
        } catch (NoSuchFileException expected) {
            System.out.println(expected.getClass().getSimpleName() + "/" + expected.getFile());
        }
        try {
            Files.write(output, new byte[] { 0 }, StandardOpenOption.READ);
            throw new AssertionError("accepted READ option");
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getClass().getSimpleName() + "/" + expected.getMessage());
        }

        Files.write(output, new byte[0]);
        System.out.println("empty=" + Files.size(output));
        Method method = Files.class.getMethod("write", Path.class, byte[].class, OpenOption[].class);
        System.out.println(method.isVarArgs() + "/" + (method.getExceptionTypes()[0] == IOException.class));
    }
}
