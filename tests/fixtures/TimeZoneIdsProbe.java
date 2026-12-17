import java.time.ZoneId;
import java.util.Arrays;
import java.util.Set;
import java.util.TimeZone;

public class TimeZoneIdsProbe {
    public static void main(String[] args) {
        String[] ids = TimeZone.getAvailableIDs();
        // The order of the short aliases can change between JVM invocations.
        Arrays.sort(ids);
        System.out.println(ids.length);
        for (String id : ids) {
            TimeZone zone = TimeZone.getTimeZone(id);
            System.out.println(id + "/" + zone.getID() + "/" + zone.getRawOffset());
            if (id.startsWith("SystemV/")) {
                // January, early April, July and November 2025.
                for (long time : new long[]{1735689600000L, 1743465600000L, 1751328000000L, 1761955200000L}) {
                    System.out.println(zone.getOffset(time));
                }
            }
        }
        ids[0] = null;
        System.out.println(TimeZone.getAvailableIDs()[0] != null);

        Set<String> regions = ZoneId.getAvailableZoneIds();
        String[] names = regions.toArray(new String[0]);
        Arrays.sort(names);
        for (String name : names) System.out.println(name);
        regions.clear();
        System.out.println(ZoneId.getAvailableZoneIds().size());

        for (int quarter = -48; quarter <= 56; quarter++) {
            int offset = quarter * 900000;
            String[] matches = TimeZone.getAvailableIDs(offset);
            System.out.println(offset);
            for (String id : matches) {
                System.out.println(id);
                if (TimeZone.getTimeZone(id).getRawOffset() != offset) throw new AssertionError(id);
            }
        }
        System.out.println(TimeZone.getAvailableIDs(1).length);
        System.out.println(TimeZone.getAvailableIDs(Integer.MIN_VALUE).length);
    }
}
