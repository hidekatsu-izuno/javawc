import java.io.IOException;
import java.time.*;
import java.time.format.*;
import java.util.Locale;

public class FormatToProbe implements Appendable {
    int calls;
    Exception failure;
    public Appendable append(CharSequence value) throws IOException {
        System.out.println(++calls + "/" + value.getClass().getName() + "/" + value);
        if (failure instanceof IOException) throw (IOException) failure;
        if (failure != null) throw (RuntimeException) failure;
        return this;
    }
    public Appendable append(char c) { throw new AssertionError(); }
    public Appendable append(CharSequence cs, int start, int end) { throw new AssertionError(); }

    public static void main(String[] args) {
        FormatToProbe sink = new FormatToProbe();
        LocalDate date = LocalDate.of(2024, 2, 29);
        DateTimeFormatter f = DateTimeFormatter.ofPattern("uuuu-MM-dd", Locale.ROOT);
        StringBuilder sb = new StringBuilder("date=");
        f.formatTo(date, sb);
        System.out.println(sb);
        f.formatTo(date, sink);
        try { f.formatTo(Year.of(2024), sink); }
        catch (DateTimeException e) { System.out.println(e.getClass().getName() + "/" + sink.calls); }
        try { f.formatTo(null, null); }
        catch (NullPointerException e) { System.out.println(e.getMessage()); }
        try { f.formatTo(date, null); }
        catch (NullPointerException e) { System.out.println(e.getMessage()); }
        sink.failure = new IOException("full");
        try { f.formatTo(date, sink); }
        catch (DateTimeException e) { System.out.println(e.getMessage() + "/" + (e.getCause() == sink.failure)); }
        sink.failure = new IllegalArgumentException();
        try { f.formatTo(date, sink); }
        catch (IllegalArgumentException e) { System.out.println(e == sink.failure); }
    }
}
