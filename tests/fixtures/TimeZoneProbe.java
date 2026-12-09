package java.util;

public final class TimeZone {
    private static native String getSystemTimeZoneID(String javaHome);
    private static native String getSystemGMTOffsetID();

    public static void verify(int setting) {
        String expectedId = setting == 0 ? "Asia/Kathmandu" : setting == 1 ? "NPT-5:45" : "EST5";
        String expectedOffset = setting == 2 ? "GMT-05:00" : "GMT+05:45";
        if (getSystemTimeZoneID(null) != null)
            throw new RuntimeException("time zone query with a null Java home");
        if (!expectedId.equals(getSystemTimeZoneID("/unused")))
            throw new RuntimeException("time zone ID");
        if (!expectedOffset.equals(getSystemGMTOffsetID()))
            throw new RuntimeException("GMT offset");
    }
}
