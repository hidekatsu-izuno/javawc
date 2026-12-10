import org.springframework.http.ContentDisposition;

public final class SpringContentDispositionProbe {
    public static void main(String[] args) {
        String header = "attachment; filename=\"report.txt\""
                + "; creation-date=\"Wed, 1 Jan 2020 07:11:22 GMT\""
                + "; modification-date=\"Wed, 1 Jan 2020 16:11:22 +0900\"";
        ContentDisposition original = ContentDisposition.parse(header);
        System.out.println(original.getType() + " " + original.getFilename());
        System.out.println(original.getCreationDate().toInstant());
        System.out.println(original.getModificationDate().toInstant());
        System.out.println(original.getCreationDate().equals(original.getModificationDate()));
        System.out.println(original.toString());
        ContentDisposition copy = ContentDisposition.parse(original.toString());
        System.out.println(original.equals(copy));
        System.out.println(original.hashCode() == copy.hashCode());
        ContentDisposition invalid = ContentDisposition.parse("attachment; read-date=\"not a date\"");
        System.out.println(invalid.getReadDate() == null);
        ContentDisposition encoded = ContentDisposition.parse(
                "attachment; filename=\"=?UTF-8?B?5pel5pys6KqeLnR4dA==?=\"");
        System.out.println(encoded.getFilename());
    }
}
