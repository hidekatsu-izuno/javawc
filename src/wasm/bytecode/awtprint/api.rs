use super::*;
type Entry = (&'static str, &'static str, u16, &'static [&'static str]);
pub(super) fn entries(owner: Class) -> &'static [Entry] {
    match owner {
        PrinterJob => &[
            (
                "getPrinterJob",
                "()Ljava/awt/print/PrinterJob;",
                PUBLIC | STATIC,
                &[],
            ),
            (
                "lookupPrintServices",
                "()[Ljavax/print/PrintService;",
                PUBLIC | STATIC,
                &[],
            ),
            (
                "lookupStreamPrintServices",
                "(Ljava/lang/String;)[Ljavax/print/StreamPrintServiceFactory;",
                PUBLIC | STATIC,
                &[],
            ),
            ("<init>", "()V", PUBLIC, &[]),
            (
                "getPrintService",
                "()Ljavax/print/PrintService;",
                PUBLIC,
                &[],
            ),
            (
                "setPrintService",
                "(Ljavax/print/PrintService;)V",
                PUBLIC,
                &["java/awt/print/PrinterException"],
            ),
            (
                "setPrintable",
                "(Ljava/awt/print/Printable;)V",
                PUBLIC | ABSTRACT,
                &[],
            ),
            (
                "setPrintable",
                "(Ljava/awt/print/Printable;Ljava/awt/print/PageFormat;)V",
                PUBLIC | ABSTRACT,
                &[],
            ),
            (
                "setPageable",
                "(Ljava/awt/print/Pageable;)V",
                PUBLIC | ABSTRACT,
                &["java/lang/NullPointerException"],
            ),
            (
                "printDialog",
                "()Z",
                PUBLIC | ABSTRACT,
                &["java/awt/HeadlessException"],
            ),
            (
                "printDialog",
                "(Ljavax/print/attribute/PrintRequestAttributeSet;)Z",
                PUBLIC,
                &["java/awt/HeadlessException"],
            ),
            (
                "pageDialog",
                "(Ljava/awt/print/PageFormat;)Ljava/awt/print/PageFormat;",
                PUBLIC | ABSTRACT,
                &["java/awt/HeadlessException"],
            ),
            (
                "pageDialog",
                "(Ljavax/print/attribute/PrintRequestAttributeSet;)Ljava/awt/print/PageFormat;",
                PUBLIC,
                &["java/awt/HeadlessException"],
            ),
            (
                "defaultPage",
                "(Ljava/awt/print/PageFormat;)Ljava/awt/print/PageFormat;",
                PUBLIC | ABSTRACT,
                &[],
            ),
            ("defaultPage", "()Ljava/awt/print/PageFormat;", PUBLIC, &[]),
            (
                "getPageFormat",
                "(Ljavax/print/attribute/PrintRequestAttributeSet;)Ljava/awt/print/PageFormat;",
                PUBLIC,
                &[],
            ),
            (
                "validatePage",
                "(Ljava/awt/print/PageFormat;)Ljava/awt/print/PageFormat;",
                PUBLIC | ABSTRACT,
                &[],
            ),
            (
                "print",
                "()V",
                PUBLIC | ABSTRACT,
                &["java/awt/print/PrinterException"],
            ),
            (
                "print",
                "(Ljavax/print/attribute/PrintRequestAttributeSet;)V",
                PUBLIC,
                &["java/awt/print/PrinterException"],
            ),
            ("setCopies", "(I)V", PUBLIC | ABSTRACT, &[]),
            ("getCopies", "()I", PUBLIC | ABSTRACT, &[]),
            (
                "getUserName",
                "()Ljava/lang/String;",
                PUBLIC | ABSTRACT,
                &[],
            ),
            (
                "setJobName",
                "(Ljava/lang/String;)V",
                PUBLIC | ABSTRACT,
                &[],
            ),
            ("getJobName", "()Ljava/lang/String;", PUBLIC | ABSTRACT, &[]),
            ("cancel", "()V", PUBLIC | ABSTRACT, &[]),
            ("isCancelled", "()Z", PUBLIC | ABSTRACT, &[]),
        ],
        PrinterGraphics => &[(
            "getPrinterJob",
            "()Ljava/awt/print/PrinterJob;",
            PUBLIC | ABSTRACT,
            &[],
        )],
        Printable => &[(
            "print",
            "(Ljava/awt/Graphics;Ljava/awt/print/PageFormat;I)I",
            PUBLIC | ABSTRACT,
            &["java/awt/print/PrinterException"],
        )],
        Pageable => &[
            ("getNumberOfPages", "()I", PUBLIC | ABSTRACT, &[]),
            (
                "getPageFormat",
                "(I)Ljava/awt/print/PageFormat;",
                PUBLIC | ABSTRACT,
                &["java/lang/IndexOutOfBoundsException"],
            ),
            (
                "getPrintable",
                "(I)Ljava/awt/print/Printable;",
                PUBLIC | ABSTRACT,
                &["java/lang/IndexOutOfBoundsException"],
            ),
        ],
        Book => &[
            ("<init>", "()V", PUBLIC, &[]),
            ("getNumberOfPages", "()I", PUBLIC, &[]),
            (
                "getPageFormat",
                "(I)Ljava/awt/print/PageFormat;",
                PUBLIC,
                &["java/lang/IndexOutOfBoundsException"],
            ),
            (
                "getPrintable",
                "(I)Ljava/awt/print/Printable;",
                PUBLIC,
                &["java/lang/IndexOutOfBoundsException"],
            ),
            (
                "setPage",
                "(ILjava/awt/print/Printable;Ljava/awt/print/PageFormat;)V",
                PUBLIC,
                &["java/lang/IndexOutOfBoundsException"],
            ),
            (
                "append",
                "(Ljava/awt/print/Printable;Ljava/awt/print/PageFormat;)V",
                PUBLIC,
                &[],
            ),
            (
                "append",
                "(Ljava/awt/print/Printable;Ljava/awt/print/PageFormat;I)V",
                PUBLIC,
                &[],
            ),
        ],
        Paper => &[
            ("<init>", "()V", PUBLIC, &[]),
            ("clone", "()Ljava/lang/Object;", PUBLIC, &[]),
            ("getHeight", "()D", PUBLIC, &[]),
            ("setSize", "(DD)V", PUBLIC, &[]),
            ("getWidth", "()D", PUBLIC, &[]),
            ("setImageableArea", "(DDDD)V", PUBLIC, &[]),
            ("getImageableX", "()D", PUBLIC, &[]),
            ("getImageableY", "()D", PUBLIC, &[]),
            ("getImageableWidth", "()D", PUBLIC, &[]),
            ("getImageableHeight", "()D", PUBLIC, &[]),
        ],
        PageFormat => &[
            ("<init>", "()V", PUBLIC, &[]),
            ("clone", "()Ljava/lang/Object;", PUBLIC, &[]),
            ("getWidth", "()D", PUBLIC, &[]),
            ("getHeight", "()D", PUBLIC, &[]),
            ("getImageableX", "()D", PUBLIC, &[]),
            ("getImageableY", "()D", PUBLIC, &[]),
            ("getImageableWidth", "()D", PUBLIC, &[]),
            ("getImageableHeight", "()D", PUBLIC, &[]),
            ("getPaper", "()Ljava/awt/print/Paper;", PUBLIC, &[]),
            ("setPaper", "(Ljava/awt/print/Paper;)V", PUBLIC, &[]),
            (
                "setOrientation",
                "(I)V",
                PUBLIC,
                &["java/lang/IllegalArgumentException"],
            ),
            ("getOrientation", "()I", PUBLIC, &[]),
            ("getMatrix", "()[D", PUBLIC, &[]),
        ],
        PrinterException => &[
            ("<init>", "()V", PUBLIC, &[]),
            ("<init>", "(Ljava/lang/String;)V", PUBLIC, &[]),
        ],
        PrinterAbortException => &[
            ("<init>", "()V", PUBLIC, &[]),
            ("<init>", "(Ljava/lang/String;)V", PUBLIC, &[]),
        ],
        PrinterIOException => &[
            ("<init>", "(Ljava/io/IOException;)V", PUBLIC, &[]),
            ("getIOException", "()Ljava/io/IOException;", PUBLIC, &[]),
            ("getCause", "()Ljava/lang/Throwable;", PUBLIC, &[]),
        ],
        RasterJob => entries(PrinterJob),
        PrinterSurface => &[
            (
                "getPrinterJob",
                "()Ljava/awt/print/PrinterJob;",
                PUBLIC,
                &[],
            ),
            ("create", "()Ljava/awt/Graphics;", PUBLIC, &[]),
        ],
    }
}
pub(in crate::wasm::bytecode) fn method_exceptions(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> &'static [&'static str] {
    Class::ALL
        .iter()
        .find(|ty| ty.name() == owner)
        .and_then(|ty| {
            entries(*ty)
                .iter()
                .find(|(n, d, _, _)| *n == name && *d == descriptor)
        })
        .map_or(&[], |e| e.3)
}
