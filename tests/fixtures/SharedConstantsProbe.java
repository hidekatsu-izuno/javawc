import java.io.InputStream;
import java.lang.invoke.MethodHandles;
import java.math.BigDecimal;
import java.nio.ByteOrder;
import java.time.DayOfWeek;
import java.time.Instant;
import java.util.Collections;
import java.util.concurrent.TimeUnit;

public class SharedConstantsProbe {
    public interface Reader {
        Object[] values();
    }

    public static void main(String[] args) throws Exception {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        Class<?> body;
        try (InputStream in = SharedConstantsProbe.class.getResourceAsStream("/reader.bin")) {
            body = lookup.defineClass(in.readAllBytes());
        }
        Reader reader = (Reader) body.getConstructor().newInstance();
        Object zero = BigDecimal.ZERO;
        Object[] remote = reader.values();
        Object[] local = {zero, BigDecimal.TEN, ByteOrder.BIG_ENDIAN, DayOfWeek.FRIDAY,
                Instant.EPOCH, TimeUnit.SECONDS, Collections.EMPTY_LIST, Boolean.TRUE,
                Integer.valueOf(123), Long.valueOf(-128), Character.valueOf('x')};
        for (int i = 0; i < local.length; i++) {
            System.out.println(i + " " + (local[i] == remote[i]));
        }
        System.out.println("reflect " + (BigDecimal.class.getField("TEN").get(null) == remote[1]));
    }
}

class SharedConstantsReader implements SharedConstantsProbe.Reader {
    public SharedConstantsReader() {}

    public Object[] values() {
        return new Object[] {BigDecimal.ZERO, BigDecimal.TEN, ByteOrder.BIG_ENDIAN, DayOfWeek.FRIDAY,
                Instant.EPOCH, TimeUnit.SECONDS, Collections.EMPTY_LIST, Boolean.valueOf(true),
                Integer.valueOf(123), Long.valueOf(-128), Character.valueOf('x')};
    }
}
