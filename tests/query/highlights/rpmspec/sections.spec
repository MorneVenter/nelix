%global commit 1234
# ^ @constant.builtin
#       ^ @function.macro
Name:           nelix
# ^ @type
Version:        26.12
#               ^ @constant.numeric.float
BuildRequires:  cargo
#               ^ @namespace

%description
# ^ @type
An editor.

%build
# ^ @function.builtin
cargo build
# ^ @function

%if 0%{?fedora}
# ^ @keyword.control.conditional
%endif

%files
# ^ @type
%license LICENSE
# ^ @keyword.storage.type
