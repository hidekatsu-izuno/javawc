import java.io.*;
import java.nio.charset.*;
import java.nio.file.*;
import java.util.Arrays;
import java.util.Formatter;

public class PrintFileProbe {
    static void show(PrintWriter writer, File file) throws Exception {
        writer.print("Aβ");
        writer.close();
        System.out.println(writer.checkError() + " " + Arrays.toString(Files.readAllBytes(file.toPath())));
    }

    public static void main(String[] args) throws Exception {
        File file = new File(args[0]);
        String path = file.getPath();
        show(new PrintWriter(path), file);
        show(new PrintWriter(file), file);
        show(new PrintWriter(path, "X-Shift"), file);
        show(new PrintWriter(file, "IBM-819"), file);
        try {
            new PrintWriter(file, "not a charset");
        } catch (UnsupportedEncodingException e) {
            System.out.println(e.getMessage() + " " + Arrays.toString(Files.readAllBytes(file.toPath())));
        }
        try {
            new PrintWriter(path, (String)null);
        } catch (NullPointerException e) {
            System.out.println(e.getMessage());
        }

        Charset custom = Charset.forName("X-Shift");
        BufferedWriter writer = Files.newBufferedWriter(file.toPath(), custom);
        writer.write("abc");
        writer.close();
        System.out.println(Arrays.toString(Files.readAllBytes(file.toPath())));
        writer = Files.newBufferedWriter(file.toPath(), custom);
        writer.write("β");
        try {
            writer.close();
        } catch (UnmappableCharacterException e) {
            System.out.println("strict " + e.getInputLength());
        }
        try (Formatter fmt = new Formatter(file, "X-Shift")) {
            fmt.format("%s-%d", "AB", 42);
        }
        System.out.println(Arrays.toString(Files.readAllBytes(file.toPath())));
        try {
            new Formatter(path, "X-Missing");
        } catch (UnsupportedEncodingException e) {
            System.out.println(e.getMessage() + " " + Arrays.toString(Files.readAllBytes(file.toPath())));
        }
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (Formatter fmt = new Formatter(bytes, "X-Shift")) {
            fmt.format("%s", "abc");
        }
        System.out.println(Arrays.toString(bytes.toByteArray()));
        try {
            Files.newBufferedWriter(file.toPath(), new CustomCoderProbe.Shift() {
                public CharsetEncoder newEncoder() { throw new UnsupportedOperationException("factory"); }
            });
        } catch (UnsupportedOperationException e) {
            System.out.println(e.getMessage() + " " + Arrays.toString(Files.readAllBytes(file.toPath())));
        }
    }
}
