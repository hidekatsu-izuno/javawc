import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.lang.management.CompilationMXBean;
import java.lang.management.ManagementFactory;
import java.lang.reflect.Method;

public final class CompilationMXBeanProbe {
    private static final String PAYLOAD = "CompilationMXBeanProbe$Payload";

    public static final class Payload {
        public static int eval(int seed) {
            int value = seed;
            for (int i = 0; i < 32; i++) {
                switch (value & 7) {
                    case 0: value += i + 23; break;
                    case 1: value ^= value << 7; break;
                    case 2: value += value >>> 5; break;
                    case 3: value -= i * 8; break;
                    case 4: value *= 31; break;
                    case 5: value += value << 3; break;
                    case 6: value -= 64; break;
                    default: value ^= i - 2;
                }
            }
            return value;
        }
    }

    private static final class Loader extends ClassLoader {
        Class<?> define(byte[] classBytes) {
            return defineClass(PAYLOAD, classBytes, 0, classBytes.length);
        }
    }

    private static byte[] bytes() throws Exception {
        try (InputStream stream = CompilationMXBeanProbe.class.getResourceAsStream("/" + PAYLOAD + ".class")) {
            if (stream == null) {
                throw new AssertionError("Missing class payload");
            }
            ByteArrayOutputStream output = new ByteArrayOutputStream();
            byte[] chunk = new byte[1024];
            for (int read; (read = stream.read(chunk)) != -1;) {
                output.write(chunk, 0, read);
            }
            return output.toByteArray();
        }
    }

    public static void main(String[] args) throws Exception {
        CompilationMXBean bean = ManagementFactory.getCompilationMXBean();
        System.out.println("backend|" + bean.getName());
        System.out.println("probe|bean|" + (bean == ManagementFactory.getCompilationMXBean()) + "|"
                + bean.getObjectName().getCanonicalName() + "|" + bean.isCompilationTimeMonitoringSupported());
        System.out.println("probe|method|" + CompilationMXBean.class.getMethod("getTotalCompilationTime")
                .getReturnType().getName());
        byte[] classBytes = bytes();
        long before = bean.getTotalCompilationTime();
        long result = 0;
        for (int i = 0; i < 8; i++) {
            Class<?> type = new Loader().define(classBytes);
            Method eval = type.getMethod("eval", int.class);
            result += ((Integer) eval.invoke(null, i + 80)).intValue();
            result += ((Integer) eval.invoke(null, i + 400)).intValue();
        }
        long after = bean.getTotalCompilationTime();
        System.out.println("probe|compilation|" + (before >= 0) + "|" + (after >= before) + "|" + result);
        if (args.length != 0) {
            System.out.println("accounting|" + (before > 0) + "|" + (after > before));
        }
    }
}
