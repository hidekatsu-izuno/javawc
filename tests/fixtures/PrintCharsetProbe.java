import java.io.*;
import java.nio.charset.Charset;
import java.nio.file.Files;
import java.util.Arrays;
import java.util.Formatter;
import java.util.Locale;

public class PrintCharsetProbe {
    public static void main(String[] args) throws Exception {
        PrintFileProbe.main(args);
        File file = new File(args[0]);
        Charset cs = new CustomCoderProbe.Shift();
        PrintFileProbe.show(new PrintWriter(file, cs), file);
        PrintFileProbe.show(new PrintWriter(file.getPath(), cs), file);
        try {
            new PrintWriter(file, (Charset)null);
        } catch (NullPointerException e) {
            System.out.println(e.getMessage() + " " + Arrays.toString(Files.readAllBytes(file.toPath())));
        }
        ByteArrayOutputStream output = new ByteArrayOutputStream();
        PrintWriter writer = new PrintWriter(output, true, cs);
        writer.print("abc");
        System.out.println(output.size());
        writer.println("β");
        System.out.println(Arrays.toString(output.toByteArray()));
        writer.close();
        System.out.println(writer.checkError());
        try (Formatter fmt = new Formatter(file, cs, Locale.ROOT)) {
            fmt.format("%s", "xy");
        }
        try (FileWriter append = new FileWriter(file, cs, true)) {
            append.write("Z");
        }
        System.out.println(Arrays.toString(Files.readAllBytes(file.toPath())));
    }
}
