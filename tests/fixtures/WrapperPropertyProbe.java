public final class WrapperPropertyProbe {
    public static void main(String[] args) throws Exception {
        System.out.println(Boolean.getBoolean("probe.bool") + "|" + Boolean.getBoolean(null)
                + "|" + Boolean.getBoolean("") + "|" + Boolean.getBoolean("probe.absent"));
        System.setProperty("probe.bool", " TRUE");
        System.out.println(Boolean.getBoolean("probe.bool"));
        System.setProperty("probe.bool", "TrUe");
        System.out.println(Boolean.getBoolean("probe.bool"));

        System.setProperty("probe.hex", "-#80");
        System.setProperty("probe.octal", "077");
        System.setProperty("probe.long", "-0x8000000000000000");
        System.setProperty("probe.bad", "0xG");
        System.out.println(Integer.getInteger("probe.hex") + "|" + Integer.getInteger("probe.octal", 99)
                + "|" + Long.getLong("probe.long") + "|" + Long.getLong("probe.octal", 99L));
        System.out.println(Integer.getInteger("probe.long") + "|" + Long.getLong("probe.bad"));
        Integer integer = Integer.valueOf(4191);
        Long wide = Long.valueOf(5678912345L);
        System.out.println((Integer.getInteger("probe.bad", integer) == integer) + "|"
                + (Long.getLong("probe.bad", wide) == wide));
        System.out.println(Integer.getInteger(null, -99) + "|" + Long.getLong("", -123L));
        System.out.println(Integer.getInteger("probe.absent", (Integer) null) + "|"
                + Long.getLong("probe.absent", (Long) null));
        System.out.println(Boolean.class.getMethod("getBoolean", String.class).getReturnType().getName());
        System.out.println(Integer.class.getMethod("getInteger", String.class, Integer.class).getReturnType().getName());
        System.out.println(Long.class.getMethod("getLong", String.class, long.class).getReturnType().getName());
    }
}
