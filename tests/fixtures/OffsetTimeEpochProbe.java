import java.time.*;

public class OffsetTimeEpochProbe {
    public static void main(String[] args) {
        for (LocalDate d : new LocalDate[]{LocalDate.MIN,LocalDate.ofEpochDay(-1),
                LocalDate.ofEpochDay(0),LocalDate.MAX}) {
            for (ZoneOffset offset : new ZoneOffset[]{ZoneOffset.MAX, ZoneOffset.MIN, ZoneOffset.UTC}) {
                OffsetTime t = OffsetTime.of(12,34,56,999999999,offset);
                System.out.println(t.toEpochSecond(d));
            }
        }
    }
}
