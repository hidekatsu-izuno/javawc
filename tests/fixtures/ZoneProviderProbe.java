import java.time.*;
import java.time.zone.*;
import java.util.*;

public class ZoneProviderProbe extends ZoneRulesProvider {
    static final String ID = "Demo/Quarter";
    static final String LIVE = "Demo/Live";
    int hour = 3;
    int refreshes;

    protected Set<String> provideZoneIds() {
        return new HashSet<>(Arrays.asList(ID, LIVE));
    }
    protected ZoneRules provideRules(String name, boolean cache) {
        if (LIVE.equals(name) && cache) return null;
        return ZoneRules.of(ZoneOffset.ofHoursMinutes(hour, 15));
    }
    protected NavigableMap<String,ZoneRules> provideVersions(String name) {
        TreeMap<String,ZoneRules> versions = new TreeMap<>();
        versions.put("custom", provideRules(name, false));
        return versions;
    }
    protected boolean provideRefresh() {
        refreshes++;
        hour = 4;
        return refreshes == 1;
    }
    public static void main(String[] args) {
        Throwable cause = new IllegalArgumentException();
        System.out.println(new ZoneRulesException("zone", cause).getCause() == cause);
        System.out.println(getAvailableZoneIds().contains("Asia/Tokyo"));
        System.out.println(getRules("Asia/Tokyo", false).getOffset(Instant.EPOCH));
        NavigableMap<String,ZoneRules> builtin = getVersions("Europe/Paris");
        System.out.println(!builtin.lastKey().isEmpty() && builtin.lastEntry().getValue()
            .getOffset(Instant.EPOCH).equals(ZoneOffset.ofHours(1)));
        try { getRules("Test/Unknown", true); }
        catch (ZoneRulesException expected) { System.out.println("unknown"); }
        Set<String> snapshot = getAvailableZoneIds();
        ZoneProviderProbe provider = new ZoneProviderProbe();
        registerProvider(provider);
        System.out.println(snapshot.contains(ID));
        System.out.println(ZoneId.getAvailableZoneIds().contains(ID));
        System.out.println(getAvailableZoneIds().contains(LIVE));
        System.out.println(getVersions(ID).lastKey());
        ZoneId cached = ZoneId.of(ID);
        ZoneId live = ZoneId.of(LIVE);
        System.out.println(cached.getRules().getOffset(Instant.EPOCH));
        System.out.println(live.getRules().getOffset(Instant.EPOCH));
        System.out.println(refresh());
        System.out.println(cached.getRules().getOffset(Instant.EPOCH));
        System.out.println(live.getRules().getOffset(Instant.EPOCH));
        System.out.println(getRules(ID, false).getOffset(Instant.EPOCH));
        System.out.println(refresh());
        System.out.println(provider.refreshes);
        try { registerProvider(provider); }
        catch (ZoneRulesException expected) { System.out.println("duplicate"); }
    }
}
