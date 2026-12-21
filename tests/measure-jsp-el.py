"""Separate JSP lowering from the comparison servlet and its dependencies.

Run under tools/low-load with the --jsp-tags app.war and an output directory.
Use each subdirectory as JAVAWC_MEASURE_DIR for servlet_code_sizes.
"""
from copy import copy
from io import BytesIO
from pathlib import Path
import sys
from zipfile import ZipFile


def page(path, value):
    if path.endswith('.jspx'):
        return ('<jsp:root xmlns:jsp="http://java.sun.com/JSP/Page" version="3.0">'
                '<jsp:text>fixed</jsp:text></jsp:root>').encode()
    return b'fixed' if path != 'welcome/index.jsp' else value


def static_library(data):
    """Remove the last parameter read in the nested resource JAR."""
    out = BytesIO()
    with ZipFile(BytesIO(data)) as jar, ZipFile(out, 'w') as target:
        for entry in jar.infolist():
            content = jar.read(entry)
            if entry.filename == 'META-INF/resources/library.jsp':
                assert b'${param.name}' in content
                content = content.replace(b'${param.name}', b'fixed')
            target.writestr(copy(entry), content)
    return out.getvalue()


def without_objects(xml):
    # Keep the class and JDBC driver in the WAR. Only drop the two registration lines.
    lines = xml.splitlines(keepends=True)
    remaining = [line for line in lines if b'<servlet-name>objects</servlet-name>' not in line]
    assert len(lines) - len(remaining) == 2
    return b''.join(remaining)


def variants(war, out):
    with ZipFile(war) as source:
        assert 'welcome/index.jsp' in source.namelist()
        for name, value in (
            # The first five variants preserve all JAR bytes including library.jsp.
            ('static', b'fixed'),
            ('param', b'${param.name}'),
            ('name', b'${missing.name}'),
            ('value', b'${missing.value}'),
            ('bean', b'<jsp:useBean id="item" class="fixture.PageBean"/>${item.label}'),
            ('no-el', b'fixed'),
            ('no-el-no-servlet', b'fixed'),
            ('original-no-servlet', None),
            ('static-no-servlet', b'fixed'),
            ('param-no-servlet', b'${param.name}'),
            ('lookup-no-servlet', b'${missing}'),
            ('unknown-no-servlet', b'${missing.noSuchAccessorInWar}'),
            ('test-no-servlet', b'${missing.name == null}'),
            ('name-no-servlet', b'${missing.name}'),
            ('value-no-servlet', b'${missing.value}'),
            ('constant-pool-no-servlet', b'${missing.constantPool}'),
            ('parameters-no-servlet', b'${missing.parameters}'),
            ('jdbc-no-servlet', b'<% java.sql.DriverManager.getDrivers(); %>fixed'),
            ('sql-source-no-servlet', b'fixed'),
            ('without-sql-no-servlet', None),
        ):
            dest = out / name / 'app.war'
            dest.parent.mkdir(parents=True, exist_ok=True)
            with ZipFile(dest, 'x') as target:
                for entry in source.infolist():
                    path = entry.filename
                    if name == 'sql-source-no-servlet' and path == 'WEB-INF/sqlSource.jsp':
                        data = source.read(entry)
                    elif name == 'without-sql-no-servlet' and path.startswith('WEB-INF/sql') and path.endswith('.jsp'):
                        data = b'fixed'
                    elif value is not None and path.endswith(('.jsp', '.jspx', '.jspf', '.page')):
                        data = page(path, value)
                    else:
                        data = source.read(entry)
                    if name.startswith('no-el') and path == 'WEB-INF/lib/pages.jar':
                        data = static_library(data)
                    if name.endswith('-no-servlet') and path == 'WEB-INF/web.xml':
                        data = without_objects(data)
                    target.writestr(copy(entry), data)


if __name__ == '__main__':
    variants(Path(sys.argv[1]), Path(sys.argv[2]))
