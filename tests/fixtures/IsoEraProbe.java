import java.time.*;
import java.time.chrono.*;
import java.time.temporal.*;
import java.util.List;

public class IsoEraProbe {
    public static void main(String[] args) throws Exception {
        IsoChronology iso = IsoChronology.INSTANCE;
        Chronology api = iso;
        List<Era> eras = api.eras();
        System.out.println(eras);
        try { System.out.println(eras.set(0, IsoEra.CE)); }
        catch (UnsupportedOperationException e) { System.out.println("immutable"); }
        System.out.println(iso.eras());
        System.out.println(Chronology.class.getMethod("eras").getGenericReturnType().getTypeName());
        System.out.println(IsoChronology.class.getMethod("eras").getGenericReturnType().getTypeName());
        for (IsoEra e : IsoEra.values()) {
            Era era = api.eraOf(e.getValue());
            System.out.println(e == era);
            System.out.println(IsoEra.valueOf(e.name()) == e);
            System.out.println(IsoEra.of(e.ordinal()) == iso.eraOf(e.ordinal()));
            System.out.println(era.getValue());
            System.out.println(era.get(ChronoField.ERA));
            System.out.println(era.getLong(ChronoField.ERA));
            System.out.println(era.range(ChronoField.ERA));
            System.out.println(era.query(TemporalQueries.precision()));
            System.out.println(era.query(TemporalQueries.chronology()) == null);
            System.out.println(era.isSupported(null));
            for (ChronoField f : ChronoField.values()) {
                if (era.isSupported(f)) System.out.println(f);
            }
            try { era.getLong(ChronoField.YEAR); }
            catch (DateTimeException ex) { System.out.println(ex); }
            try { era.get(ChronoField.YEAR); }
            catch (DateTimeException ex) { System.out.println(ex); }
            System.out.println(era.adjustInto(LocalDate.of(2001, 4, 5)));
            for (int year : new int[]{-1,0,1,2,5,400,999999999}) {
                LocalDate d = iso.date(e, year, 3, 1);
                ChronoLocalDate c = api.date(era, year, 3, 1);
                System.out.println(d);
                System.out.println(d.getEra());
                System.out.println(c.getEra());
                System.out.println(api.prolepticYear(era, year));
                System.out.println(iso.dateYearDay(e, year, 60));
                System.out.println(api.dateYearDay(era, year, 60));
            }
        }
        System.out.println(iso.date(IsoEra.BCE, 1000000000, 1, 1));
        for (int value : new int[]{-1,2,Integer.MAX_VALUE}) {
            try { iso.eraOf(value); } catch (DateTimeException e) { System.out.println(e); }
        }
        try { api.prolepticYear(null,1); } catch (ClassCastException e) { System.out.println(e); }
        try { api.prolepticYear(() -> 1,1); } catch (ClassCastException e) { System.out.println(e); }
    }
}
