import java.io.BufferedWriter;
import java.io.IOException;
import java.io.OutputStream;
import java.nio.channels.ClosedChannelException;
import java.nio.charset.Charset;
import java.nio.charset.MalformedInputException;
import java.nio.charset.StandardCharsets;
import java.nio.charset.UnmappableCharacterException;
import java.nio.file.FileAlreadyExistsException;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.NoSuchFileException;
import java.nio.file.OpenOption;
import java.nio.file.Path;
import java.nio.file.Paths;

import static java.nio.file.StandardOpenOption.*;

public class FileOutputProbe {
    public static void main(String[] args) throws IOException {
        Path payload = Paths.get("payload.txt");
        try (BufferedWriter writer = Files.newBufferedWriter(payload)) {
            writer.write("古い内容");
        }
        try (BufferedWriter writer = Files.newBufferedWriter(payload)) {
            writer.write("ABC");
        }
        try (OutputStream stream = Files.newOutputStream(payload, WRITE, DSYNC)) {
            stream.write('a');
        }
        try (BufferedWriter first = Files.newBufferedWriter(payload, APPEND);
             BufferedWriter second = Files.newBufferedWriter(payload, APPEND)) {
            first.write("é");
            first.flush();
            second.write("日本語");
            second.flush();
            first.write("😀");
            first.newLine();
        }
        try (BufferedWriter writer = Files.newBufferedWriter(Paths.get("utf16.txt"), StandardCharsets.UTF_16)) {
            writer.write(new char[] {'α', '\ud83d'});
            writer.flush();
            writer.write('\ude00');
        }
        byte[] bytes = new byte[150000];
        for (int index = 0; index < bytes.length; index++) {
            bytes[index] = (byte) (31 * index + index / 251);
        }
        try (OutputStream stream = Files.newOutputStream(Paths.get("large.bin"))) {
            stream.write(bytes, 123, 145678);
        }
        try (OutputStream stream = Files.newOutputStream(Paths.get("exclusive.bin"), CREATE_NEW, SYNC)) {
            stream.write(new byte[] {1, 2, 3, 4}, 1, 2);
        }
        try (OutputStream ignored = Files.newOutputStream(Paths.get("exclusive.bin"), CREATE_NEW)) {
            System.out.println("exclusive creation succeeded twice");
        } catch (FileAlreadyExistsException expected) {
            System.out.println(expected.getFile());
        }
        try (BufferedWriter ignored = Files.newBufferedWriter(Paths.get("missing/child"))) {
            System.out.println("missing parent was accepted");
        } catch (NoSuchFileException expected) {
            System.out.println(expected.getFile());
        }
        try (OutputStream ignored = Files.newOutputStream(payload, READ)) {
            System.out.println("read option was accepted");
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        try (OutputStream ignored = Files.newOutputStream(payload, APPEND, TRUNCATE_EXISTING)) {
            System.out.println("conflicting flags were accepted");
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        try (BufferedWriter ignored = Files.newBufferedWriter(Paths.get("null-charset"), (Charset) null)) {
            System.out.println("null charset was accepted");
        } catch (NullPointerException expected) {
            System.out.println(!Files.exists(Paths.get("null-charset")));
        }
        try (OutputStream ignored = Files.newOutputStream(payload, new OpenOption[] {null})) {
            System.out.println("null option was accepted");
        } catch (NullPointerException expected) {
            System.out.println("null option rejected");
        }
        try (OutputStream ignored = Files.newOutputStream(Paths.get("symlink"), LinkOption.NOFOLLOW_LINKS)) {
            System.out.println("symlink was accepted");
        } catch (IOException expected) {
            System.out.println(expected.getClass().getName());
        }

        try (OutputStream stream = Files.newOutputStream(Paths.get("temporary"), CREATE_NEW, DELETE_ON_CLOSE)) {
            stream.write(42);
        }
        System.out.println(Files.exists(Paths.get("temporary")));
        OutputStream closed = Files.newOutputStream(Paths.get("closed"));
        closed.close();
        closed.close();
        closed.write(new byte[0]);
        try {
            closed.write(42);
        } catch (ClosedChannelException expected) {
            System.out.println("closed stream rejected the write");
        }
        try (BufferedWriter writer = Files.newBufferedWriter(Paths.get("ascii.txt"), StandardCharsets.US_ASCII)) {
            writer.write("abcé");
        } catch (UnmappableCharacterException expected) {
            System.out.println(expected.getInputLength());
        }
        try (BufferedWriter writer = Files.newBufferedWriter(Paths.get("malformed.txt"))) {
            writer.write('\ud83d');
        } catch (MalformedInputException expected) {
            System.out.println(expected.getInputLength());
        }
        System.out.println(values().length);
        System.out.println(valueOf("APPEND").ordinal());
    }
}
