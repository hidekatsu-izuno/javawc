import java.io.DataOutputStream;
import java.nio.file.*;
import java.time.chrono.HijrahChronology;
import java.time.temporal.ChronoField;

public class HijrahMonths {
    public static void main(String[] args) throws Exception {
        HijrahChronology c = HijrahChronology.INSTANCE;
        int first = (int)c.range(ChronoField.YEAR).getMinimum();
        int last = (int)c.range(ChronoField.YEAR).getMaximum();
        long base = c.date(first, 1, 1).toEpochDay();
        if (first != 1300 || last != 1600 || base != -31826) throw new AssertionError(c);
        try (DataOutputStream out = new DataOutputStream(Files.newOutputStream(Paths.get(args[0])))) {
            for (int y = first; y <= last; y++) {
                int mask = 0;
                for (int m = 1; m <= 12; m++) {
                    int length = c.date(y, m, 1).lengthOfMonth();
                    if (length < 29 || length > 30) throw new AssertionError(length);
                    mask |= (length - 29) << (m - 1);
                }
                long extra = c.date(y, 1, 1).toEpochDay() - base - (y - first) * 354L;
                if (extra < 0 || extra > 255) throw new AssertionError(extra);
                out.writeByte((int)extra);
                out.writeShort(mask);
            }
        }
    }
}
