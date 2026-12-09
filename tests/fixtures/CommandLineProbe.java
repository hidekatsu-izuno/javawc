import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.Reader;
import java.io.StringReader;
import java.nio.charset.MalformedInputException;
import java.nio.charset.StandardCharsets;
import java.nio.file.FileSystemException;
import java.nio.file.NoSuchFileException;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import jdk.internal.opt.CommandLine;

// Compile and run with --add-exports jdk.internal.opt/jdk.internal.opt=ALL-UNNAMED.
// Run in a directory containing args.txt, an invalid UTF-8 bad.txt, and subdirectory/.
// Set JAVAWC_ARG_TEST to a quoted argument list and JAVAWC_BAD_QUOTE to an unmatched quote.
public class CommandLineProbe {
    static class ClosingStream extends ByteArrayInputStream {
        ClosingStream(String text) { super(text.getBytes(StandardCharsets.UTF_8)); }
        @Override public void close() { System.out.println("closed"); }
    }

    static class FailingStream extends InputStream {
        @Override public int read() throws IOException { throw new IOException("read"); }
        @Override public byte[] readAllBytes() throws IOException { throw new IOException("readAllBytes"); }
        @Override public void close() throws IOException { throw new IOException("close"); }
    }

    static class LateFailure extends InputStream {
        private boolean first = true;
        @Override public int read() throws IOException { throw new IOException("unexpected byte read"); }
        @Override public int read(byte[] out, int offset, int length) throws IOException {
            if (!first) throw new IOException("late");
            first = false;
            out[offset] = 'a';
            out[offset + 1] = ' ';
            return 2;
        }
    }

    static class OneByteStream extends ByteArrayInputStream {
        OneByteStream(String text) { super(text.getBytes(StandardCharsets.UTF_8)); }
        @Override public int read(byte[] out, int offset, int length) {
            return super.read(out, offset, Math.min(length, 1));
        }
    }

    static class RecordingReader extends Reader {
        private final String text = "a bb";
        private int position;
        @Override public int read(char[] out, int offset, int length) {
            System.out.println("read:" + position);
            if (position == text.length()) return -1;
            out[offset] = text.charAt(position++);
            return 1;
        }
        @Override public void close() {}
    }

    static void token(String value) {
        System.out.print(value.length());
        for (int i = 0; i < value.length(); i++) {
            System.out.print(' ');
            System.out.print((int) value.charAt(i));
        }
        System.out.println();
    }

    static void tokens(List<String> values) {
        System.out.println(values.size());
        for (String value : values) token(value);
    }

    public static void main(String[] args) throws Exception {
        tokens(CommandLine.parse("JAVAWC_ARG_TEST", Arrays.asList("@@literal", "@", "runtime")));
        tokens(CommandLine.parse(Arrays.asList("before", "@args.txt", "@@direct", "after")));
        String[] array = CommandLine.parse("head", "@args.txt", "tail");
        System.out.println(array.getClass().getName());
        tokens(Arrays.asList(array));
        try {
            CommandLine.parse("@missing.txt");
        } catch (NoSuchFileException ex) {
            System.out.println(ex.getFile());
            System.out.println(ex.getOtherFile());
            System.out.println(ex.getReason());
            System.out.println(ex.getMessage());
        }
        try {
            CommandLine.parse("@bad.txt");
        } catch (MalformedInputException ex) {
            System.out.println(ex.getMessage());
        }
        try {
            CommandLine.parse("@subdirectory");
        } catch (IOException ex) {
            System.out.println(ex.getMessage());
        }
        String key = "JAVAWC_BAD_QUOTE";
        try {
            CommandLine.parse(key, Arrays.asList("unused"));
        } catch (CommandLine.UnmatchedQuote ex) {
            System.out.println(ex.variableName == key);
            System.out.println(ex.getMessage());
        }
        FileSystemException failure = new FileSystemException("src", "dest", "reason");
        System.out.println(failure.getMessage());
        System.out.println(failure.getReason());
        List<String> stream = new ArrayList<>();
        CommandLine.loadCmdFile(new ClosingStream("# first\n'stream item' '@literal'"), stream);
        tokens(stream);
        try {
            CommandLine.loadCmdFile(new FailingStream(), stream);
        } catch (IOException ex) {
            System.out.println(ex.getMessage());
            System.out.println(ex.getSuppressed()[0].getMessage());
        }
        List<String> prefix = new ArrayList<>();
        try {
            CommandLine.loadCmdFile(new LateFailure(), prefix);
        } catch (IOException ex) {
            System.out.println(ex.getMessage());
        }
        tokens(prefix);
        List<String> unicode = new ArrayList<>();
        CommandLine.loadCmdFile(new OneByteStream("é 😀"), unicode);
        tokens(unicode);
        try {
            throw new StackOverflowError("explicit");
        } catch (VirtualMachineError ex) {
            System.out.println(ex.getClass().getName() + " " + ex.getMessage());
        }
        CommandLine.Tokenizer tokenizer = new CommandLine.Tokenizer(new StringReader("# skipped\n''  x \"open\nnext\\path"));
        for (String arg; (arg = tokenizer.nextToken()) != null;) token(arg);
        CommandLine.Tokenizer incremental = new CommandLine.Tokenizer(new RecordingReader());
        System.out.println("created");
        System.out.println(incremental.nextToken());
        System.out.println("between");
        System.out.println(incremental.nextToken());
        System.out.println(incremental.nextToken() == null);
    }
}
