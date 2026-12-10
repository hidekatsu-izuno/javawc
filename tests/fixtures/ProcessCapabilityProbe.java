import java.io.IOException;
import java.io.InputStream;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Map;

public final class ProcessCapabilityProbe {
    private static String read(InputStream input) throws IOException {
        StringBuilder result = new StringBuilder();
        byte[] buffer = new byte[7];
        int count;
        while ((count = input.read(buffer, 1, buffer.length - 2)) != -1) {
            for (int i = 1; i <= count; i++) {
                result.append((char) (buffer[i] & 255));
            }
        }
        return result.toString();
    }

    private static void unavailable(String name) {
        try {
            new ProcessBuilder(name).start();
            System.out.println("unexpected launch");
        } catch (IOException expected) {
            System.out.println("denied=" + expected.getClass().getName());
        }
    }

    public static void main(String[] args) throws Exception {
        if (args.length != 0) {
            unavailable(args[0]);
            return;
        }
        List<String> command = new ArrayList<>(Arrays.asList("unused", "%s|%s", "left", "right"));
        ProcessBuilder builder = new ProcessBuilder(command);
        command.set(0, "printf");
        Map<String, String> env = builder.environment();
        env.remove("JAVA_TOOL_OPTIONS");
        Process text = builder.start();
        text.getOutputStream().close();
        System.out.println("argv=" + (builder.command() == command) + "/" + read(text.getInputStream())
            + "/" + text.getErrorStream().read() + "/" + text.waitFor() + "/" + text.exitValue()
            + "/" + text.isAlive());

        Process pipe = new ProcessBuilder("cat").start();
        pipe.getOutputStream().write(new byte[] { 0, 65, (byte) 255, 0 }, 1, 2);
        pipe.getOutputStream().write(66);
        pipe.getOutputStream().close();
        InputStream result = pipe.getInputStream();
        System.out.println("pipe=" + result.read() + "/" + result.read() + "/" + result.read()
            + "/" + result.read() + "/" + pipe.waitFor());

        final Process large = new ProcessBuilder("cat").start();
        final int[] received = { 0 };
        Thread reader = new Thread(new Runnable() {
            @Override
            public void run() {
                byte[] bytes = new byte[4096];
                try {
                    int count;
                    while ((count = large.getInputStream().read(bytes)) != -1) {
                        received[0] += count;
                    }
                } catch (IOException failure) {
                    throw new AssertionError(failure);
                }
            }
        });
        reader.start();
        large.getOutputStream().write(new byte[262144]);
        large.getOutputStream().close();
        reader.join();
        System.out.println("large=" + received[0] + "/" + large.waitFor());

        String[] words = { "printenv", "JAVAWC_PROCESS_PROBE" };
        ProcessBuilder copy = new ProcessBuilder();
        System.out.println("builder=" + (copy.command(words) == copy));
        words[0] = "unused";
        Process fromEnv = copy.start();
        fromEnv.getOutputStream().close();
        System.out.println("env=" + read(fromEnv.getInputStream()).trim() + "/" + fromEnv.waitFor());

        Process destroyed = new ProcessBuilder("sleep", "5").start();
        System.out.println("alive=" + destroyed.isAlive());
        try {
            destroyed.exitValue();
        } catch (IllegalThreadStateException expected) {
            System.out.println("early=" + expected.getClass().getName());
        }
        System.out.println("destroy=" + (destroyed.destroyForcibly() == destroyed)
            + "/" + destroyed.waitFor() + "/" + destroyed.exitValue() + "/" + destroyed.isAlive());
        Process terminated = new ProcessBuilder("sleep", "5").start();
        terminated.destroy();
        System.out.println("terminate=" + terminated.waitFor() + "/" + terminated.isAlive());
        Runtime runtime = Runtime.getRuntime();
        Process execArray = runtime.exec(new String[] { "printf", "%s", "literal space" });
        Process execText = runtime.exec("printf\t%s\nleft|right");
        System.out.println("exec=" + read(execArray.getInputStream()) + "/" + execArray.waitFor()
            + "/" + read(execText.getInputStream()) + "/" + execText.waitFor());
        try {
            runtime.exec("");
        } catch (IllegalArgumentException expected) {
            System.out.println("empty=" + expected.getMessage());
        }
        try {
            runtime.exec(" \t\n");
        } catch (IndexOutOfBoundsException expected) {
            System.out.println("blank=" + expected.getClass().getName());
        }
        unavailable("javawc-no-such-process");
    }
}
