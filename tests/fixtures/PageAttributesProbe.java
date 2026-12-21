import java.awt.PageAttributes;
import java.awt.PageAttributes.*;
import java.util.Locale;

public class PageAttributesProbe {
    static void check(boolean ok) {
        if (!ok) throw new AssertionError();
    }

    static void show(PageAttributes page) {
        System.out.println(page.toString());
        System.out.println(page.hashCode());
        PageAttributes copy = new PageAttributes(page);
        check(page.equals(copy) && copy.hashCode() == page.hashCode());
        check(!page.equals(null) && !page.equals("page"));
        check(page.equals(page.clone()));
    }

    public static void main(String[] args) {
        Locale.setDefault(Locale.US);
        PageAttributes page = new PageAttributes();
        show(page);
        check(page.getMedia() == MediaType.LETTER && MediaType.NOTE == MediaType.NA_LETTER);
        Locale.setDefault(Locale.CANADA);
        page.setMediaToDefault();
        check(page.getMedia() == MediaType.LETTER);
        Locale.setDefault(Locale.JAPAN);
        page.setMediaToDefault();
        check(page.getMedia() == MediaType.A4 && MediaType.A4 == MediaType.ISO_A4);
        check(MediaType.ISO_C4_ENVELOPE == MediaType.C4);
        check(MediaType.ENV_10 == MediaType.NA_NUMBER_10_ENVELOPE);
        check(MediaType.ENV_PERSONAL == MediaType.PERSONAL);
        System.out.println(MediaType.ENV_PERSONAL.toString());
        System.out.println(MediaType.ENV_PERSONAL.hashCode());

        int[] dpi = {300, 600, 4};
        PageAttributes custom = new PageAttributes(ColorType.COLOR, MediaType.ENV_10,
                OrientationRequestedType.LANDSCAPE, OriginType.PRINTABLE, PrintQualityType.DRAFT, dpi);
        dpi[0] = 1;
        custom.getPrinterResolution()[1] = 1;
        check(custom.getPrinterResolution()[0] == 300 && custom.getPrinterResolution()[1] == 600);
        show(custom);
        page.set(custom);
        custom.setColor(ColorType.MONOCHROME);
        custom.setMedia(MediaType.B5);
        custom.setOrigin(OriginType.PHYSICAL);
        custom.setPrintQuality(5);
        custom.setOrientationRequested(3);
        custom.setPrinterResolution(150);
        check(page.getColor() == ColorType.COLOR && page.getOrigin() == OriginType.PRINTABLE);
        check(custom.getPrintQuality() == PrintQualityType.HIGH);
        check(custom.getOrientationRequested() == OrientationRequestedType.PORTRAIT);
        show(custom);
        page.setPrintQualityToDefault();
        page.setOrientationRequestedToDefault();
        page.setPrinterResolutionToDefault();
        show(page);

        for (int[] invalid : new int[][] {null, {}, {0, 100, 3}, {1, -1, 4}, {1, 2, 5}}) {
            try {
                page.setPrinterResolution(invalid);
                throw new AssertionError();
            } catch (IllegalArgumentException e) {
                System.out.println(e.getMessage());
            }
        }
        try { page.setOrientationRequested(2); throw new AssertionError(); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { page.setMedia(null); throw new AssertionError(); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        check(page.getPrinterResolution()[0] == 72);
    }
}
