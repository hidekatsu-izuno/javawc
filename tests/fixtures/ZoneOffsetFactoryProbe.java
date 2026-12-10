import java.time.DateTimeException;
import java.time.ZoneId;
import java.time.ZoneOffset;

public final class ZoneOffsetFactoryProbe {
    private static void validate(int hours, int minutes, int seconds) {
        try {
            System.out.println(ZoneOffset.ofHoursMinutesSeconds(hours, minutes, seconds));
        } catch (DateTimeException e) {
            System.out.println(e.getMessage());
        }
    }

    public static void main(String[] args) {
        System.out.println(ZoneOffset.ofHours(5) + ":" + ZoneOffset.ofHoursMinutes(5, 30)
            + ":" + ZoneOffset.ofHoursMinutesSeconds(-5, -30, -40));
        System.out.println("sign=" + ZoneOffset.ofHoursMinutesSeconds(0, -10, -5)
            + ":" + ZoneOffset.ofHoursMinutesSeconds(0, 0, -1));
        for (int[] values : new int[][] {
            {-19, 60, -4}, {-2, 2, -5}, {2, -2, -5}, {0, -2, 5},
            {0, 60, 60}, {0, -60, 0}, {0, Integer.MIN_VALUE, 0},
            {0, 0, -60}, {0, 0, Integer.MIN_VALUE}, {18, 1, 0}, {-18, -1, -1}
        }) {
            validate(values[0], values[1], values[2]);
        }
        System.out.println("constants=" + (ZoneOffset.ofHours(18) == ZoneOffset.MAX) + ":"
            + (ZoneOffset.ofHours(-18) == ZoneOffset.MIN) + ":" + (ZoneOffset.ofHours(0) == ZoneOffset.UTC));
        ZoneOffset quarter = ZoneOffset.ofHoursMinutes(2, 15);
        System.out.println("canonical=" + (quarter == ZoneOffset.of("+02:15"))
            + ":" + (quarter == ZoneOffset.ofTotalSeconds(8100))
            + ":" + (quarter == ZoneId.of("+02:15")));
        System.out.println("uncached=" + (ZoneOffset.ofHoursMinutesSeconds(2, 15, 1) == ZoneOffset.of("+02:15:01")));
    }
}
