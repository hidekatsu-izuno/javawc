import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.util.Arrays;

public final class RuntimeExecOptionsProbe {
    private interface Start {
        Process run() throws IOException;
    }

    private static String read(Process process) throws Exception {
        process.getOutputStream().close();
        try (InputStream input = process.getInputStream()) {
            ByteArrayOutputStream output = new ByteArrayOutputStream();
            byte[] buffer = new byte[32];
            for (int n; (n = input.read(buffer)) != -1;) {
                output.write(buffer, 0, n);
            }
            return output.toString("UTF-8");
        }
    }

    private static String line(String text) {
        return text == null ? "null" : text.replace("\n", "\\n").replace('\0', '#');
    }

    private static void probe(String name, Start call) throws Exception {
        try {
            Process result = call.run();
            System.out.println(name + "|ok|" + line(read(result)) + "|" + result.waitFor());
        } catch (RuntimeException | IOException failure) {
            Throwable cause = failure.getCause();
            System.out.println(name + "|" + failure.getClass().getName() + "|" + line(failure.getMessage())
                    + "|" + (cause == null ? "null" : line(cause.getMessage())));
        }
    }

    private static void restricted(String label, Start start) throws Exception {
        try {
            Process process = start.run();
            read(process);
            process.waitFor();
            System.out.println(label + "|unexpected launch");
        } catch (IOException expected) {
            System.out.println(label + "|" + expected.getClass().getName());
        }
    }

    public static void main(String[] args) throws Exception {
        Runtime runtime = Runtime.getRuntime();
        String[] print = { "printenv", "JAVAWC_VALUE" };
        String[] pwd = { "pwd" };
        if (args[0].equals("restricted")) {
            restricted("program", () -> runtime.exec(new String[] { "ungranted" }, null, null));
            restricted("environment", () -> runtime.exec(print, new String[] { "JAVAWC_VALUE=ungranted" }, null));
            restricted("outside", () -> runtime.exec(pwd, null, new File("/outside-javawc")));
            restricted("symlink", () -> runtime.exec(pwd, null, new File("escape")));
            return;
        }

        probe("array", () -> runtime.exec(print));
        probe("text", () -> runtime.exec("printf\t%s\nliteral|argument"));
        probe("array-env", () -> runtime.exec(print,
                new String[] { "ignored", "JAVAWC_VALUE=unapproved", "JAVAWC_VALUE=known" }));
        probe("text-env", () -> runtime.exec("printenv JAVAWC_VALUE", new String[0]));
        probe("env-nul", () -> runtime.exec(print, new String[] { "JAVAWC_VALUE=known\0ignored" }, null));
        probe("env-newline", () -> runtime.exec("printenv JAVAWC_LINES",
                new String[] { "JAVAWC_LINES=known\0ignored\nline" }, null));

        File nested = new File(args[0], "nested");
        Process arrayDirectory = runtime.exec(pwd, null, nested);
        Process textDirectory = runtime.exec("pwd", null, new File("nested"));
        ProcessBuilder builder = new ProcessBuilder(pwd);
        System.out.println("directory|" + (builder.directory() == null) + "|"
                + (builder.directory(nested) == builder) + "|" + (builder.directory() == nested));
        Process builderDirectory = builder.start();
        System.out.println("cwd|" + read(arrayDirectory).trim().endsWith("/nested") + "|"
                + read(textDirectory).trim().endsWith("/nested") + "|"
                + read(builderDirectory).trim().endsWith("/nested") + "|"
                + arrayDirectory.waitFor() + textDirectory.waitFor() + builderDirectory.waitFor());

        probe("null-text", () -> runtime.exec((String) null, new String[] { null }, null));
        probe("null-array", () -> runtime.exec((String[]) null, new String[] { null }, null));
        probe("empty-text", () -> runtime.exec("", new String[] { null }, null));
        probe("blank-text", () -> runtime.exec(" \t\n", new String[] { null }, null));
        probe("empty-array", () -> runtime.exec(new String[0], null, null));
        probe("null-entry", () -> runtime.exec(new String[] { null }, null, null));
        probe("null-order", () -> runtime.exec(new String[] { null }, new String[] { null }, null));
        probe("nul-command", () -> runtime.exec(new String[] { "bad\0name" }, null, new File("missing")));
        probe("invalid-env", () -> runtime.exec(new String[] { null }, new String[] { "X=a\0cut\n\0remain" }, null));
        probe("missing-cwd", () -> runtime.exec(pwd, null, new File("absent-javawc-cwd")));
        probe("empty-cwd", () -> runtime.exec(pwd, null, new File("")));
        System.out.println("throws|" + Arrays.toString(Runtime.class
                .getMethod("exec", String[].class, String[].class, File.class).getExceptionTypes()));
    }
}
