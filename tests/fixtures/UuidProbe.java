import java.nio.charset.StandardCharsets;
import java.util.UUID;

public final class UuidProbe {
    private static void failure(Runnable operation) {
        try {
            operation.run();
        } catch (RuntimeException failure) {
            System.out.println(failure.getClass().getSimpleName() + ": " + failure.getMessage());
        }
    }

    public static void main(String[] args) {
        UUID time = UUID.fromString("F81D4FAE-7DEC-11D0-A765-00A0C91E6BF6");
        System.out.println(time + " " + time.version() + " " + time.variant());
        System.out.println(time.timestamp() + " " + time.clockSequence() + " " + time.node());
        UUID parts = new UUID(time.getMostSignificantBits(), time.getLeastSignificantBits());
        System.out.println(time.equals(parts) + " " + time.equals(null) + " " + time.equals(""));
        System.out.println(time.hashCode() + " " + parts.hashCode());
        System.out.println(time.compareTo(parts) + " " + time.compareTo(new UUID(0, 0)));
        Comparable<UUID> comparable = new UUID(0, Long.MAX_VALUE);
        System.out.println(comparable.compareTo(new UUID(0, Long.MIN_VALUE)));
        for (long bits : new long[] {0, Long.MIN_VALUE, -4611686018427387904L, -2305843009213693952L}) {
            System.out.println(new UUID(0, bits).variant());
        }

        UUID name = UUID.nameUUIDFromBytes("javawc日本語".getBytes(StandardCharsets.UTF_8));
        System.out.println(name + " " + name.version() + " " + name.variant());
        UUID random = UUID.randomUUID();
        System.out.println(random.version() + " " + random.variant() + " " + random.equals(UUID.fromString(random.toString())));
        failure(random::timestamp);
        failure(random::clockSequence);
        failure(random::node);
        failure(() -> UUID.nameUUIDFromBytes(null));
        failure(() -> time.compareTo(null));

        for (String value : new String[] {null, "", "1-2-3-4-5", "1-2-3-4-5-", "1-2-3-4-",
                "-2-3-4-5", "+1-2-3-4-5", "1-+2-3-4-5", "1-2-3-4-xyz", "1--3-4-5", "1-2-3-4-+",
                "000000001-0000-0000-0000-000000000000", "10000-10000-10000-10000-1",
                "123456789012345678-0-0-0-0", "Ａ-２-3-4-5", " 1-2-3-4-5"}) {
            failure(() -> System.out.println(UUID.fromString(value)));
        }
    }
}
