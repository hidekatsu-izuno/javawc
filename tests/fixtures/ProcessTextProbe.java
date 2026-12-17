import java.io.BufferedReader;
import java.io.BufferedWriter;
import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;

public class ProcessTextProbe {
    public static void main(String[] args) throws Exception {
        System.out.println("native=" + System.getProperty("native.encoding"));
        System.setProperty("native.encoding", "UTF-16BE");
        Process child = new ProcessBuilder("cat").start();
        try {
            BufferedReader reader = child.inputReader();
            BufferedReader error = child.errorReader();
            BufferedWriter writer = child.outputWriter();
            Charset utf8 = Charset.forName("UTF8");
            System.out.println(reader == child.inputReader(utf8));
            System.out.println(error == child.errorReader(utf8));
            System.out.println(writer == child.outputWriter(utf8));
            System.out.println(error == reader);
            try {
                child.inputReader(null);
                throw new AssertionError("null charset");
            } catch (NullPointerException expected) {
                System.out.println(expected.getMessage());
            }
            try {
                child.errorReader(StandardCharsets.UTF_16LE);
                throw new AssertionError("changed charset");
            } catch (IllegalStateException expected) {
                System.out.println(expected.getMessage());
            }
            writer.write("東京\n");
            writer.close();
            System.out.println(reader.readLine());
            System.out.println(error.read());
            System.out.println(child.waitFor());
        } finally {
            child.destroyForcibly();
        }

        Process encoded = new ProcessBuilder("cat").start();
        try {
            BufferedWriter writer = encoded.outputWriter(StandardCharsets.UTF_16LE);
            BufferedReader reader = encoded.inputReader(StandardCharsets.UTF_16LE);
            try {
                encoded.outputWriter();
                throw new AssertionError("changed charset");
            } catch (IllegalStateException expected) {
                System.out.println(expected.getMessage());
            }
            try {
                encoded.inputReader();
                throw new AssertionError("changed charset");
            } catch (IllegalStateException expected) {
                System.out.println(expected.getMessage());
            }
            writer.write("abcΩ\n");
            writer.close();
            System.out.println(reader.readLine());
            System.out.println(encoded.waitFor());
            System.out.println(writer == encoded.outputWriter(StandardCharsets.UTF_16LE));
        } finally {
            encoded.destroyForcibly();
        }
    }
}
