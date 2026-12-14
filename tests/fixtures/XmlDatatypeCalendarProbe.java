import javax.xml.datatype.DatatypeFactory;
import javax.xml.datatype.Duration;
import javax.xml.datatype.XMLGregorianCalendar;

public class XmlDatatypeCalendarProbe {
    public static void main(String[] args) throws Exception {
        DatatypeFactory f = DatatypeFactory.newInstance();
        XMLGregorianCalendar xml = f.newXMLGregorianCalendar("2024-02-29T10:15:00.125+05:30");
        java.util.GregorianCalendar start = xml.toGregorianCalendar();
        System.out.println(start.getTimeInMillis() + " " + xml.getTimeZone(0).getID());
        System.out.println(f.newXMLGregorianCalendar(start));
        java.util.GregorianCalendar partial = f.newXMLGregorianCalendar("--03-05").toGregorianCalendar(null, null, xml);
        System.out.println(f.newXMLGregorianCalendar(partial));
        Duration calendar = f.newDuration("P1M");
        System.out.println(calendar.getTimeInMillis(start) + " " + calendar.normalizeWith(start));
        calendar.addTo(start);
        System.out.println(f.newXMLGregorianCalendar(start));
        Duration elapsed = f.newDuration("PT2.375S");
        java.util.Date d = new java.util.Date(0);
        System.out.println(elapsed.getTimeInMillis(d) + " " + d.getTime());
        elapsed.addTo(d);
        System.out.println(d.getTime());
    }
}
