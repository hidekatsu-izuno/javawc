import javax.print.attribute.*;
import javax.print.attribute.standard.*;
import java.util.Arrays;

public final class PrintRangesProbe {
    public static void main(String[] args) {
        PageRanges pages = new PageRanges("8:11, 2, 4-6, 1, 3,10-16,9-7");
        System.out.println(pages + " " + pages.hashCode());
        System.out.println(pages.equals(new PageRanges(new int[][]{{1, 6}, {8}, {9,16}})));
        System.out.println(pages.contains(new Copies(3)) + " " + pages.contains(7));
        System.out.println(pages.next(6) + " " + pages.next(9) + " " + pages.next(16));
        int[][] members = pages.getMembers();
        members[0][0] = 2;
        System.out.println(Arrays.deepToString(pages.getMembers()));
        System.out.println(new CopiesSupported(1, 5) + " " + new JobImpressionsSupported(0, 10));
        try { new NumberUpSupported(0); }
        catch (IllegalArgumentException ex) { System.out.println("range"); }
        try { new PageRanges("5-4"); }
        catch (IllegalArgumentException ex) { System.out.println("empty"); }
        PrinterResolution res = new PrinterResolution(300, 600, ResolutionSyntax.DPI);
        System.out.println(res + " " + res.toString(ResolutionSyntax.DPI, "dpi"));
        System.out.println(res.getFeedResolution(ResolutionSyntax.DPCM));
        System.out.println(res.lessThanOrEquals(new PrinterResolution(400, 600, ResolutionSyntax.DPI)));
        System.out.println(Arrays.toString(res.getResolution(ResolutionSyntax.DPI)));
        MediaPrintableArea area = new MediaPrintableArea(1f, 2f, 10f, 20f, MediaPrintableArea.MM);
        System.out.println(area + " " + area.toString(1000, "mm") + " " + area.hashCode());
        System.out.println(Arrays.toString(area.getPrintableArea(1000)));
        MediaSize a4 = MediaSize.ISO.A4;
        System.out.println(a4 + " " + a4.toString(MediaSize.MM, "mm"));
        System.out.println(Arrays.toString(a4.getSize(MediaSize.MM)));
        System.out.println(a4 == MediaSize.getMediaSizeForName(MediaSizeName.ISO_A4));
        System.out.println(a4.equals(new MediaSize(210, 297, MediaSize.MM)));
        System.out.println(MediaSize.findMedia(8.5f, 11f, MediaSize.INCH));
        System.out.println(MediaSize.NA.LETTER.getMediaSizeName());
    }
}
