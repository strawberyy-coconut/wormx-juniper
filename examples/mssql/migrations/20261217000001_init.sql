CREATE TABLE dbo.app_users (
    id BIGINT IDENTITY(1,1) NOT NULL PRIMARY KEY,
    name NVARCHAR(200) NOT NULL,
    email NVARCHAR(200) NULL,
    active BIT NOT NULL CONSTRAINT DF_app_users_active DEFAULT 1
);

CREATE TABLE dbo.app_todos (
    id BIGINT IDENTITY(1,1) NOT NULL PRIMARY KEY,
    user_id BIGINT NOT NULL,
    title NVARCHAR(200) NOT NULL,
    completed BIT NOT NULL CONSTRAINT DF_app_todos_completed DEFAULT 0,
    CONSTRAINT FK_app_todos_users FOREIGN KEY (user_id) REFERENCES dbo.app_users(id)
);
