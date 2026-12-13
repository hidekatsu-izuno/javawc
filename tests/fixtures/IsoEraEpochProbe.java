import java.time.*;
import java.time.chrono.*;

public class IsoEraEpochProbe {
    public static void main(String[] args) {
        Chronology api = IsoChronology.INSTANCE;
        for (Era era : api.eras()) {
            for (int year : new int[] {0,1,2,1970,999999999}) {
                System.out.println(api.epochSecond(era,year,1,1,0,0,0,ZoneOffset.UTC));
                System.out.println(IsoChronology.INSTANCE.epochSecond(era,year,12,31,23,59,59,ZoneOffset.MIN));
            }
        }
        try { api.epochSecond(null,1,1,1,0,0,0,ZoneOffset.UTC); }
        catch (NullPointerException ex) { System.out.println(ex); }
    }
}
