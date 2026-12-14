import javax.print.*;
import javax.print.attribute.*;
import javax.print.attribute.standard.*;
import javax.print.event.*;
import java.io.ByteArrayInputStream;
import java.util.Locale;

public class IppJobProbe {
    public static void main(String[] args) throws Exception {
        PrintService service = PrintServiceLookup.lookupDefaultPrintService();
        if (service == null) {
            System.out.println("offline");
            return;
        }
        DocFlavor flavor = DocFlavor.BYTE_ARRAY.PNG;
        PrintService[] services = PrintServiceLookup.lookupPrintServices(flavor, null);
        if (services.length != 1 || services[0] != service) throw new AssertionError();
        DocPrintJob job = service.createPrintJob();
        if (job.getPrintService() != service) throw new AssertionError();
        job.addPrintJobListener(new PrintJobAdapter() {
            public void printDataTransferCompleted(PrintJobEvent e) {
                if (e.getPrintJob() != job) throw new AssertionError();
                System.out.println("sent");
            }
            public void printJobCompleted(PrintJobEvent e) { System.out.println("complete"); }
            public void printJobFailed(PrintJobEvent e) { System.out.println("failed"); }
            public void printJobNoMoreEvents(PrintJobEvent e) { System.out.println("end"); }
        });
        PrintRequestAttributeSet attrs = new HashPrintRequestAttributeSet();
        attrs.add(new Copies(3));
        attrs.add(new JobName("試験", Locale.JAPAN));
        byte[] data = new byte[]{0, 3, 13, 10, -1};
        SimpleDoc doc = new SimpleDoc(data, flavor, null);
        try { job.print(doc, attrs); }
        catch (PrintException e) { System.out.println("rejected"); return; }
        try { job.print(doc, attrs); throw new AssertionError(); }
        catch (PrintException expected) { System.out.println("single use"); }
        service.createPrintJob().print(new SimpleDoc(new ByteArrayInputStream(data),
            DocFlavor.INPUT_STREAM.PNG, null), null);
    }
}
