import java.nio.CharBuffer;
import java.nio.charset.*;
import java.nio.file.*;
import static java.nio.charset.StandardCharsets.*;
import static java.nio.file.StandardOpenOption.*;

public final class WriteStringProbe {
    public static void main(String[] args) throws Exception {
        Path file = Paths.get("text");
        System.out.println(Files.writeString(file, new StringBuilder("hello🌸")) == file);
        CharBuffer chars = CharBuffer.wrap("!abc");
        chars.position(1);
        Files.writeString(file, chars, APPEND);
        System.out.println(Files.readString(file) + ":" + chars.position());
        try { Files.writeString(file, "あ", US_ASCII); }
        catch (UnmappableCharacterException expected) { System.out.println(expected.getInputLength()); }
        try { Files.writeString(file, "\ud800"); }
        catch (UnmappableCharacterException expected) { System.out.println("isolated"); }
        try { Files.writeString(file, "\udc00", UTF_16LE); }
        catch (MalformedInputException expected) { System.out.println("malformed"); }
        System.out.println(Files.readString(file));
        try { Files.writeString(file, "fail", CREATE_NEW); }
        catch (FileAlreadyExistsException expected) { System.out.println("exists"); }
        Path utf16 = Paths.get("utf16");
        System.out.println(Files.writeString(utf16, "日本語", UTF_16LE, CREATE_NEW) == utf16);
        System.out.println(Files.readString(utf16, UTF_16LE));
        Files.writeString(Paths.get("empty"), "");
        String large = "かな🌸".repeat(1300);
        Files.writeString(Paths.get("long"), large);
        System.out.println(Files.size(Paths.get("long")));

        // UTF-8 allocation estimates leave unused capacity for ASCII input.
        Path boundary = Paths.get("boundary");
        Files.writeString(boundary, "a".repeat(8193), UTF_8);
        Files.writeString(boundary, "b".repeat(8192), APPEND);
        Files.write(boundary, new byte[]{1, 2, 3}, APPEND);
        System.out.println(Files.size(boundary));

        // Keep the defensive copy when a guest encoder controls the output buffer.
        Path custom = Paths.get("custom");
        Files.writeString(custom, "abc", new CustomCoderProbe.Shift());
        System.out.println(Files.readString(custom));
    }
}
